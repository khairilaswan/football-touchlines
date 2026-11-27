import { useEffect, useMemo, useState } from "react";
import {
  ALL_MODULES,
  createModuleInstance,
  makeId,
  MODULE_BY_KEY,
  PAGE_TEMPLATES,
  slugify,
  type ModuleCategory,
} from "../../layout/catalog";
import { createDefaultHomePage } from "../../layout/defaults";
import ModuleSettingsForm, { SPAN_OPTIONS } from "../../layout/ModuleSettingsForm";
import { updateLayout } from "../../layout/store";
import type { CustomPageConfig, LayoutConfig, PageModuleConfig } from "../../layout/types";
import Icon from "../../ui/icons";
import Modal from "../../ui/Modal";
import IconPicker from "./IconPicker";

const MOD_CATS: { id: ModuleCategory; label: string }[] = [
  { id: "widgets", label: "Widgets" },
  { id: "analytics", label: "Analytics" },
  { id: "core-pages", label: "Core Pages" },
  { id: "screens", label: "Screens" },
];

export default function PageBuilder({
  layout,
  inCareer,
}: {
  layout: LayoutConfig;
  inCareer: boolean;
}) {
  const customPages = useMemo(
    () => Object.values(layout.pages).filter((p) => p.id !== "home"),
    [layout.pages],
  );

  const [selectedPageId, setSelectedPageId] = useState<string>(() =>
    customPages[0]?.id ?? "home",
  );
  const [selectedTabId, setSelectedTabId] = useState<string>("");
  const [selectedModId, setSelectedModId] = useState<string | null>(null);
  const [rightMode, setRightMode] = useState<"catalog" | "inspector">("catalog");
  const [modCat, setModCat] = useState<ModuleCategory>("widgets");
  const [modSearch, setModSearch] = useState("");
  const [dragIdx, setDragIdx] = useState<number | null>(null);
  const [overIdx, setOverIdx] = useState<number | null>(null);

  const [newOpen, setNewOpen] = useState(false);
  const [newTitle, setNewTitle] = useState("");
  const [newTemplate, setNewTemplate] = useState(PAGE_TEMPLATES[1].id);
  const [addToMenuId, setAddToMenuId] = useState<string>(layout.menus[0]?.id ?? "");

  const page: CustomPageConfig = layout.pages[selectedPageId] ?? layout.pages.home ?? createDefaultHomePage();
  const isHome = page.id === "home";

  useEffect(() => {
    if (!page.tabs.some((t) => t.id === selectedTabId)) {
      setSelectedTabId(page.tabs[0]?.id ?? "");
      setSelectedModId(null);
    }
  }, [page.id, page.tabs, selectedTabId]);

  const activeTab = page.tabs.find((t) => t.id === selectedTabId) ?? page.tabs[0];
  const modules = activeTab?.modules ?? [];
  const selectedMod = selectedModId ? modules.find((m) => m.id === selectedModId) ?? null : null;
  const largeCount = modules.filter((m) => MODULE_BY_KEY[m.moduleKey]?.large).length;

  const catalogFiltered = useMemo(() => {
    const q = modSearch.trim().toLowerCase();
    return ALL_MODULES.filter((m) => {
      if (!q && m.category !== modCat) return false;
      if (!q) return true;
      return (
        m.label.toLowerCase().includes(q) ||
        m.tip.toLowerCase().includes(q) ||
        m.group.toLowerCase().includes(q) ||
        m.key.toLowerCase().includes(q)
      );
    });
  }, [modCat, modSearch]);

  const mutatePage = (fn: (p: CustomPageConfig, draft: LayoutConfig) => void) => {
    updateLayout((draft) => {
      if (!draft.pages[page.id]) {
        draft.pages[page.id] = JSON.parse(JSON.stringify(page));
      }
      fn(draft.pages[page.id], draft);
    });
  };

  const mutateModules = (fn: (mods: PageModuleConfig[]) => PageModuleConfig[]) => {
    if (!activeTab) return;
    mutatePage((p, draft) => {
      if (p.id === "home") draft.customizeHome = true;
      const tab = p.tabs.find((t) => t.id === activeTab.id);
      if (!tab) return;
      tab.modules = fn(tab.modules);
    });
  };

  const createNewPage = () => {
    const title = newTitle.trim();
    if (!title) return;
    let id = slugify(title);
    if (id === "home" || layout.pages[id]) {
      id = `${id}-${Math.random().toString(36).slice(2, 5)}`;
    }
    const tpl = PAGE_TEMPLATES.find((t) => t.id === newTemplate) ?? PAGE_TEMPLATES[0];
    const built = tpl.build(id, title);

    updateLayout((draft) => {
      draft.pages[id] = built;
      if (addToMenuId) {
        const g = draft.menus.find((m) => m.id === addToMenuId);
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
      }
    });

    setNewOpen(false);
    setNewTitle("");
    setSelectedPageId(id);
    setSelectedTabId(built.tabs[0]?.id ?? "");
    setSelectedModId(null);
  };

  const duplicatePage = () => {
    const copyTitle = `${page.title} Copy`;
    let id = slugify(copyTitle);
    if (id === "home" || layout.pages[id]) {
      id = `${id}-${Math.random().toString(36).slice(2, 5)}`;
    }
    const cloned: CustomPageConfig = {
      ...JSON.parse(JSON.stringify(page)),
      id,
      title: copyTitle,
    };
    for (const t of cloned.tabs) {
      t.id = makeId("tab");
      for (const m of t.modules) m.id = makeId("mod");
    }
    updateLayout((draft) => {
      draft.pages[id] = cloned;
    });
    setSelectedPageId(id);
    setSelectedTabId(cloned.tabs[0]?.id ?? "");
    setSelectedModId(null);
  };

  const deletePage = (id: string) => {
    if (id === "home") return;
    updateLayout((draft) => {
      delete draft.pages[id];
      const targetKey = `custom:${id}`;
      // Clean up any dangling menu links pointing to the deleted page.
      for (const g of draft.menus) {
        g.items = g.items
          .map((e) => {
            if (e.kind === "submenu") {
              e.items = e.items.filter((c) => c.target !== targetKey);
              return e;
            }
            if (e.subtabs) {
              e.subtabs = e.subtabs.filter((st) => st.target !== targetKey);
              if (e.subtabs.length <= 1) e.subtabs = undefined;
            }
            return e;
          })
          .filter((e) => e.kind === "submenu" || e.target !== targetKey);
      }
    });
    setSelectedPageId("home");
    setSelectedModId(null);
  };

  const handleDropModule = (targetIdx: number) => {
    if (dragIdx === null || dragIdx === targetIdx) {
      setDragIdx(null);
      setOverIdx(null);
      return;
    }
    mutateModules((mods) => {
      const next = [...mods];
      const [moved] = next.splice(dragIdx, 1);
      next.splice(targetIdx, 0, moved);
      return next;
    });
    setDragIdx(null);
    setOverIdx(null);
  };

  const addModule = (key: string) => {
    const inst = createModuleInstance(key);
    mutateModules((mods) => [...mods, inst]);
    setSelectedModId(inst.id);
    setRightMode("inspector");
  };

  const openLiveInCareer = () => {
    const target = isHome ? "home" : `custom:${page.id}`;
    window.dispatchEvent(new CustomEvent("fsw-go", { detail: target }));
  };

  return (
    <div className="ls-page-builder">
      {/* LEFT RAIL: PAGES LIST & HOME OVERRIDE */}
      <aside className="ds-card ls-pages-rail">
        <header className="ls-pane-head">
          <h3 className="ds-card-title">Pages</h3>
          <button type="button" className="small" onClick={() => setNewOpen(true)}>
            + Page
          </button>
        </header>

        <div className="ls-page-list">
          <button
            type="button"
            className={`ls-page-row ${selectedPageId === "home" ? "active" : ""}`}
            onClick={() => {
              setSelectedPageId("home");
              setSelectedModId(null);
            }}
          >
            <Icon name={layout.pages.home?.icon ?? "home"} size={15} />
            <span className="ls-page-row-name">Home (Desk)</span>
            <span className={`ds-tag ${layout.customizeHome ? "changed" : ""}`}>
              {layout.customizeHome ? "Custom" : "Stock"}
            </span>
          </button>

          <div className="ds-rail-head">Custom pages ({customPages.length})</div>

          {customPages.length === 0 ? (
            <p className="muted small" style={{ padding: "4px 6px" }}>
              No custom pages yet. Click <strong>+ Page</strong> to build one from scratch or a template.
            </p>
          ) : (
            customPages.map((p) => (
              <button
                key={p.id}
                type="button"
                className={`ls-page-row ${selectedPageId === p.id ? "active" : ""}`}
                onClick={() => {
                  setSelectedPageId(p.id);
                  setSelectedModId(null);
                }}
              >
                <Icon name={p.icon || "grid"} size={15} />
                <span className="ls-page-row-name">{p.title}</span>
                <span className="ds-chip">{p.tabs.reduce((n, t) => n + t.modules.length, 0)}</span>
              </button>
            ))
          )}
        </div>

        {/* Page Metadata */}
        <div className="ls-page-meta">
          <div className="ds-rail-head">Page properties</div>
          <label className="lp-field">
            <span className="lp-field-label">Title</span>
            <input
              value={page.title}
              onChange={(e) => mutatePage((p) => { p.title = e.target.value; })}
            />
          </label>
          <label className="lp-field">
            <span className="lp-field-label">Subtitle</span>
            <input
              value={page.subtitle ?? ""}
              placeholder="Optional subtitle"
              onChange={(e) => mutatePage((p) => { p.subtitle = e.target.value; })}
            />
          </label>
          <div className="lp-field">
            <span className="lp-field-label">Icon</span>
            <IconPicker
              value={page.icon || "grid"}
              onChange={(icon) => mutatePage((p) => { p.icon = icon; })}
            />
          </div>
          <label className="lp-field">
            <span className="lp-field-label">Grid spacing</span>
            <select
              value={page.gap ?? "md"}
              onChange={(e) => mutatePage((p) => { p.gap = e.target.value as "sm" | "md" | "lg"; })}
            >
              <option value="sm">Compact (10px)</option>
              <option value="md">Balanced (14px)</option>
              <option value="lg">Spacious (20px)</option>
            </select>
          </label>

          <div className="row tight" style={{ marginTop: 6, flexWrap: "wrap" }}>
            <button type="button" className="secondary small" onClick={duplicatePage}>
              Duplicate
            </button>
            {inCareer && (
              <button type="button" className="secondary small" onClick={openLiveInCareer}>
                Open live ↗
              </button>
            )}
            {!isHome && (
              <button type="button" className="danger small" onClick={() => deletePage(page.id)}>
                Delete
              </button>
            )}
          </div>
        </div>
      </aside>

      {/* CENTER CANVAS: VISUAL 12-COL GRID BUILDER */}
      <section className="ds-card ls-canvas-pane">
        {isHome && (
          <div className="ls-home-toggle">
            <div>
              <strong>Home Screen Mode: {layout.customizeHome ? "Custom Widget Grid" : "Stock Today's Desk"}</strong>
              <div className="muted small">
                {layout.customizeHome
                  ? "The real game renders your customized Home grid below."
                  : "Enable Custom Grid to replace stock Home with your own customizable modules."}
              </div>
            </div>
            <button
              type="button"
              className={layout.customizeHome ? "secondary small" : "small"}
              onClick={() =>
                updateLayout((draft) => {
                  draft.customizeHome = !draft.customizeHome;
                })
              }
            >
              {layout.customizeHome ? "Switch back to Stock Home" : "Enable Custom Home"}
            </button>
          </div>
        )}

        {/* Page Tabs Bar */}
        <div className="ls-tabs-bar">
          <div className="ls-tabs-strip">
            {page.tabs.map((t, tIdx) => (
              <div key={t.id} className={`ls-tab-pill ${activeTab?.id === t.id ? "active" : ""}`}>
                <button
                  type="button"
                  className="ls-tab-pill-btn"
                  onClick={() => {
                    setSelectedTabId(t.id);
                    setSelectedModId(null);
                  }}
                >
                  {t.label} <span className="muted small">({t.modules.length})</span>
                </button>
                {page.tabs.length > 1 && (
                  <button
                    type="button"
                    className="ls-tab-pill-x"
                    title="Delete tab"
                    onClick={() => {
                      mutatePage((p) => {
                        if (p.tabs.length <= 1) return;
                        p.tabs = p.tabs.filter((_, i) => i !== tIdx);
                      });
                      setSelectedModId(null);
                    }}
                  >
                    ×
                  </button>
                )}
              </div>
            ))}
          </div>
          <button
            type="button"
            className="secondary small"
            onClick={() => {
              const id = makeId("tab");
              mutatePage((p) => {
                p.tabs.push({ id, label: `Tab ${p.tabs.length + 1}`, modules: [] });
              });
              setSelectedTabId(id);
              setSelectedModId(null);
            }}
          >
            + Add tab
          </button>
        </div>

        {activeTab && (
          <div className="ls-tab-rename">
            <label className="row tight small muted">
              <span>Active tab label:</span>
              <input
                value={activeTab.label}
                onChange={(e) =>
                  mutatePage((p) => {
                    const t = p.tabs.find((x) => x.id === activeTab.id);
                    if (t) t.label = e.target.value;
                  })
                }
              />
            </label>
            <span className="muted small">
              {modules.length} module{modules.length === 1 ? "" : "s"} · 12-column responsive grid
            </span>
          </div>
        )}

        {largeCount >= 2 && (
          <p className="ds-note">
            Tip: This tab currently has <strong>{largeCount}</strong> large full-screen modules. Separating large screens into different tabs keeps layouts crisp and fast.
          </p>
        )}

        {modules.length === 0 ? (
          <div className="ds-empty ls-canvas-empty">
            <p>
              <strong>Empty canvas</strong>
            </p>
            <p className="muted small">
              Pick any widget, analytics card, core page, or full screen from the <strong>Add Modules</strong> panel on the right to drop it here.
            </p>
          </div>
        ) : (
          <div className="ls-canvas-grid">
            {modules.map((mod, idx) => {
              const def = MODULE_BY_KEY[mod.moduleKey];
              const isSelected = mod.id === selectedModId;
              return (
                <div
                  key={mod.id}
                  className={`ls-canvas-tile span-${mod.colSpan} ${isSelected ? "selected" : ""} ${dragIdx === idx ? "dragging" : ""} ${overIdx === idx && dragIdx !== idx ? "dragover" : ""} ${def?.large ? "is-large" : ""}`}
                  draggable
                  onDragStart={() => setDragIdx(idx)}
                  onDragOver={(e) => {
                    e.preventDefault();
                    if (overIdx !== idx) setOverIdx(idx);
                  }}
                  onDrop={() => handleDropModule(idx)}
                  onDragEnd={() => {
                    setDragIdx(null);
                    setOverIdx(null);
                  }}
                  onClick={() => {
                    setSelectedModId(mod.id);
                    setRightMode("inspector");
                  }}
                >
                  <div className="ls-tile-head">
                    <span className="ls-drag-grip" title="Drag to reorder">
                      ⋮⋮
                    </span>
                    <Icon name={def?.icon ?? "grid"} size={15} />
                    <strong className="ls-tile-title">{mod.title || def?.label || mod.moduleKey}</strong>
                    {def?.large && <span className="ds-tag">Full</span>}
                    <div className="ls-tile-actions" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        className="ls-mini-btn"
                        disabled={idx === 0}
                        title="Move earlier"
                        onClick={() =>
                          mutateModules((mods) => {
                            if (idx === 0) return mods;
                            const next = [...mods];
                            [next[idx - 1], next[idx]] = [next[idx], next[idx - 1]];
                            return next;
                          })
                        }
                      >
                        ↑
                      </button>
                      <button
                        type="button"
                        className="ls-mini-btn"
                        disabled={idx === modules.length - 1}
                        title="Move later"
                        onClick={() =>
                          mutateModules((mods) => {
                            if (idx >= mods.length - 1) return mods;
                            const next = [...mods];
                            [next[idx + 1], next[idx]] = [next[idx], next[idx + 1]];
                            return next;
                          })
                        }
                      >
                        ↓
                      </button>
                      <button
                        type="button"
                        className="ls-mini-btn"
                        title="Duplicate"
                        onClick={() =>
                          mutateModules((mods) => {
                            const copy: PageModuleConfig = {
                              ...JSON.parse(JSON.stringify(mod)),
                              id: makeId("mod"),
                            };
                            const next = [...mods];
                            next.splice(idx + 1, 0, copy);
                            return next;
                          })
                        }
                      >
                        ⧉
                      </button>
                      <button
                        type="button"
                        className="ls-mini-btn danger"
                        title="Remove"
                        onClick={() => {
                          mutateModules((mods) => mods.filter((m) => m.id !== mod.id));
                          if (selectedModId === mod.id) setSelectedModId(null);
                        }}
                      >
                        ×
                      </button>
                    </div>
                  </div>

                  <p className="ls-tile-tip muted small">{def?.tip ?? mod.moduleKey}</p>

                  <div className="ls-tile-foot" onClick={(e) => e.stopPropagation()}>
                    <span className="ds-chip">{def?.group ?? "Module"}</span>
                    <div className="ls-tile-spans">
                      {SPAN_OPTIONS.map((sp) => (
                        <button
                          key={sp.value}
                          type="button"
                          className={mod.colSpan === sp.value ? "on" : ""}
                          title={sp.title}
                          onClick={() =>
                            mutateModules((mods) =>
                              mods.map((m) => (m.id === mod.id ? { ...m, colSpan: sp.value } : m)),
                            )
                          }
                        >
                          {sp.label}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      {/* RIGHT PANEL: MODULE CATALOG / SELECTED MODULE INSPECTOR */}
      <aside className="ds-card ls-right-pane">
        <div className="ds-segment" role="tablist">
          <button
            type="button"
            className={rightMode === "catalog" ? "active" : ""}
            onClick={() => setRightMode("catalog")}
          >
            + Add Modules
          </button>
          <button
            type="button"
            className={rightMode === "inspector" ? "active" : ""}
            onClick={() => setRightMode("inspector")}
          >
            Module Settings
          </button>
        </div>

        {rightMode === "catalog" ? (
          <div className="ls-catalog">
            <input
              value={modSearch}
              onChange={(e) => setModSearch(e.target.value)}
              placeholder="Search widgets, analytics, pages…"
            />
            {!modSearch.trim() && (
              <div className="ls-cat-pills">
                {MOD_CATS.map((c) => (
                  <button
                    key={c.id}
                    type="button"
                    className={`ls-cat-pill ${modCat === c.id ? "active" : ""}`}
                    onClick={() => setModCat(c.id)}
                  >
                    {c.label}
                  </button>
                ))}
              </div>
            )}

            <div className="ls-catalog-list">
              {catalogFiltered.map((m) => (
                <button
                  key={m.key}
                  type="button"
                  className="ls-catalog-item"
                  onClick={() => addModule(m.key)}
                >
                  <div className="ls-catalog-item-top">
                    <Icon name={m.icon} size={14} />
                    <strong>{m.label}</strong>
                    {m.large && <span className="ds-tag">Full</span>}
                    <span className="ls-catalog-plus">+</span>
                  </div>
                  <small className="muted">{m.tip}</small>
                </button>
              ))}
              {catalogFiltered.length === 0 && <p className="muted small">No modules match "{modSearch}".</p>}
            </div>
          </div>
        ) : selectedMod ? (
          <ModuleSettingsForm
            mod={selectedMod}
            pages={layout.pages}
            onChange={(patch) =>
              mutateModules((mods) => mods.map((m) => (m.id === selectedMod.id ? { ...m, ...patch } : m)))
            }
          />
        ) : (
          <div className="ds-empty">
            <p className="muted small">Click any module card on the canvas to configure its title, width, height, and widget options.</p>
          </div>
        )}
      </aside>

      {newOpen && (
        <Modal title="Create custom page" onClose={() => setNewOpen(false)}>
          <div className="lp-mod-form">
            <label className="lp-field">
              <span className="lp-field-label">Page title</span>
              <input
                value={newTitle}
                onChange={(e) => setNewTitle(e.target.value)}
                placeholder="e.g. Matchday War Room, Scouting Hub, Boardroom"
                autoFocus
                onKeyDown={(e) => e.key === "Enter" && createNewPage()}
              />
            </label>
            <div className="lp-field">
              <span className="lp-field-label">Starting template</span>
              <div className="ls-tpl-grid">
                {PAGE_TEMPLATES.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className={`ls-tpl-card ${newTemplate === t.id ? "active" : ""}`}
                    onClick={() => setNewTemplate(t.id)}
                  >
                    <strong>{t.name}</strong>
                    <small className="muted">{t.description}</small>
                  </button>
                ))}
              </div>
            </div>
            <label className="lp-field">
              <span className="lp-field-label">Automatically add to menu</span>
              <select value={addToMenuId} onChange={(e) => setAddToMenuId(e.target.value)}>
                <option value="">Don't add to menu yet</option>
                {layout.menus.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.label}
                  </option>
                ))}
              </select>
            </label>
            <div className="row end" style={{ marginTop: 8 }}>
              <button type="button" className="secondary" onClick={() => setNewOpen(false)}>
                Cancel
              </button>
              <button type="button" disabled={!newTitle.trim()} onClick={createNewPage}>
                Create page
              </button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
