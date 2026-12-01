import { useMemo, useState } from "react";
import { BUILTIN_SCREENS, makeId, SCREEN_BY_KEY } from "../../layout/catalog";
import { updateLayout } from "../../layout/store";
import type { LayoutConfig, MenuEntryConfig, MenuGroupConfig, MenuItemConfig, MenuSubMenuConfig } from "../../layout/types";
import Icon from "../../ui/icons";
import IconPicker from "./IconPicker";

type Selection =
  | { kind: "group"; groupId: string }
  | { kind: "entry"; groupId: string; entryId: string }
  | { kind: "child"; groupId: string; submenuId: string; itemId: string }
  | null;

type DragItem =
  | { kind: "group"; groupId: string }
  | { kind: "entry"; groupId: string; entryId: string }
  | { kind: "child"; groupId: string; submenuId: string; itemId: string };

const CATEGORY_LABELS: Record<string, string> = {
  office: "Office",
  team: "Team",
  youth: "Academy & Reserves",
  matches: "Matches",
  analytics: "Data Hub / Analytics",
  transfers: "Transfers",
  club: "Club",
  world: "World",
  developer: "Developer",
};

function labelForTarget(target: string, layout: LayoutConfig): string {
  if (target.startsWith("custom:")) {
    const id = target.slice("custom:".length);
    return layout.pages[id]?.title ?? id;
  }
  return SCREEN_BY_KEY[target]?.label ?? target;
}

function iconForTarget(target: string, layout: LayoutConfig): string {
  if (target.startsWith("custom:")) {
    const id = target.slice("custom:".length);
    return layout.pages[id]?.icon ?? "grid";
  }
  return SCREEN_BY_KEY[target]?.icon ?? target;
}

export default function MenuBuilder({ layout }: { layout: LayoutConfig }) {
  const [sel, setSel] = useState<Selection>(() =>
    layout.menus[0] ? { kind: "group", groupId: layout.menus[0].id } : null,
  );
  const [paletteQuery, setPaletteQuery] = useState("");
  const [paletteFilter, setPaletteFilter] = useState<"all" | "unplaced" | "custom">("all");
  const [drag, setDrag] = useState<DragItem | null>(null);
  const [dropHint, setDropHint] = useState<string | null>(null);

  // Collect every placed target key across all menus, sub-menus, and sub-tabs.
  const placedTargets = useMemo(() => {
    const set = new Set<string>();
    const visitItem = (it: MenuItemConfig) => {
      if (it.hidden) return;
      set.add(it.target);
      for (const st of it.subtabs ?? []) {
        if (!st.hidden) set.add(st.target);
      }
    };
    for (const g of layout.menus) {
      if (g.hidden) continue;
      for (const e of g.items) {
        if (e.hidden) continue;
        if (e.kind === "submenu") {
          for (const c of e.items) visitItem(c);
        } else {
          visitItem(e);
        }
      }
    }
    return set;
  }, [layout.menus]);

  // All custom pages + built-in screens for target pickers and right palette.
  const customTargets = useMemo(
    () =>
      Object.values(layout.pages)
        .filter((p) => p.id !== "home")
        .map((p) => ({
          key: `custom:${p.id}`,
          label: p.title,
          category: "custom",
          icon: p.icon || "grid",
          tip: p.tip || p.subtitle || `Custom page: ${p.title}`,
        })),
    [layout.pages],
  );

  const paletteItems = useMemo(() => {
    const all = [
      ...customTargets,
      ...BUILTIN_SCREENS.map((s) => ({
        key: s.key,
        label: s.label,
        category: s.category,
        icon: s.icon,
        tip: s.tip,
      })),
    ];
    const q = paletteQuery.trim().toLowerCase();
    return all.filter((x) => {
      if (paletteFilter === "custom" && x.category !== "custom") return false;
      if (paletteFilter === "unplaced" && placedTargets.has(x.key)) return false;
      if (!q) return true;
      return (
        x.label.toLowerCase().includes(q) ||
        x.key.toLowerCase().includes(q) ||
        x.tip.toLowerCase().includes(q)
      );
    });
  }, [customTargets, paletteQuery, paletteFilter, placedTargets]);

  // Resolve currently selected node from live layout.
  const selectedGroup: MenuGroupConfig | null =
    sel ? layout.menus.find((g) => g.id === sel.groupId) ?? null : null;

  const selectedEntry: MenuEntryConfig | null =
    sel && (sel.kind === "entry" || sel.kind === "child") && selectedGroup
      ? selectedGroup.items.find((e) => e.id === (sel.kind === "entry" ? sel.entryId : sel.submenuId)) ?? null
      : null;

  const selectedSubmenu: MenuSubMenuConfig | null =
    selectedEntry?.kind === "submenu" ? selectedEntry : null;

  const selectedItem: MenuItemConfig | null =
    sel?.kind === "entry" && selectedEntry?.kind === "item"
      ? selectedEntry
      : sel?.kind === "child" && selectedSubmenu
        ? selectedSubmenu.items.find((c) => c.id === sel.itemId) ?? null
        : null;

  // --- Mutations ---
  const addMenu = () => {
    const id = makeId("menu");
    updateLayout((draft) => {
      draft.menus.push({
        id,
        label: `Menu ${draft.menus.length + 1}`,
        icon: "grid",
        tip: "Custom menu group",
        items: [],
      });
    });
    setSel({ kind: "group", groupId: id });
  };

  const addSubmenu = (groupId: string) => {
    const id = makeId("sub");
    updateLayout((draft) => {
      const g = draft.menus.find((m) => m.id === groupId);
      if (!g) return;
      g.items.push({
        kind: "submenu",
        id,
        label: "New Sub-menu",
        icon: "folder",
        tip: "Collapsible sub-menu",
        defaultOpen: true,
        items: [],
      });
    });
    setSel({ kind: "entry", groupId, entryId: id });
  };

  const addItemTo = (groupId: string, target: string, submenuId?: string) => {
    const id = makeId("itm");
    const newItem: MenuItemConfig = {
      kind: "item",
      id,
      target,
      label: labelForTarget(target, layout),
      icon: iconForTarget(target, layout),
      tip: SCREEN_BY_KEY[target]?.tip ?? "",
    };
    updateLayout((draft) => {
      const g = draft.menus.find((m) => m.id === groupId);
      if (!g) return;
      if (submenuId) {
        const sub = g.items.find((e): e is MenuSubMenuConfig => e.kind === "submenu" && e.id === submenuId);
        if (sub) {
          sub.items.push(newItem);
          return;
        }
      }
      g.items.push(newItem);
    });
    if (submenuId) setSel({ kind: "child", groupId, submenuId, itemId: id });
    else setSel({ kind: "entry", groupId, entryId: id });
  };

  const quickAddFromPalette = (target: string) => {
    if (sel?.kind === "child") {
      addItemTo(sel.groupId, target, sel.submenuId);
    } else if (sel?.kind === "entry" && selectedSubmenu) {
      addItemTo(sel.groupId, target, selectedSubmenu.id);
    } else if (selectedGroup) {
      addItemTo(selectedGroup.id, target);
    } else if (layout.menus[0]) {
      addItemTo(layout.menus[0].id, target);
    }
  };

  const moveGroup = (groupId: string, delta: -1 | 1) => {
    updateLayout((draft) => {
      const idx = draft.menus.findIndex((g) => g.id === groupId);
      const t = idx + delta;
      if (idx < 0 || t < 0 || t >= draft.menus.length) return;
      [draft.menus[idx], draft.menus[t]] = [draft.menus[t], draft.menus[idx]];
    });
  };

  const moveEntry = (groupId: string, entryId: string, delta: -1 | 1) => {
    updateLayout((draft) => {
      const g = draft.menus.find((m) => m.id === groupId);
      if (!g) return;
      const idx = g.items.findIndex((e) => e.id === entryId);
      const t = idx + delta;
      if (idx < 0 || t < 0 || t >= g.items.length) return;
      [g.items[idx], g.items[t]] = [g.items[t], g.items[idx]];
    });
  };

  const moveChild = (groupId: string, submenuId: string, itemId: string, delta: -1 | 1) => {
    updateLayout((draft) => {
      const g = draft.menus.find((m) => m.id === groupId);
      const sub = g?.items.find((e): e is MenuSubMenuConfig => e.kind === "submenu" && e.id === submenuId);
      if (!sub) return;
      const idx = sub.items.findIndex((c) => c.id === itemId);
      const t = idx + delta;
      if (idx < 0 || t < 0 || t >= sub.items.length) return;
      [sub.items[idx], sub.items[t]] = [sub.items[t], sub.items[idx]];
    });
  };

  const handleDropOnGroup = (targetGroupId: string) => {
    if (!drag) return;
    updateLayout((draft) => {
      if (drag.kind === "group") {
        const from = draft.menus.findIndex((g) => g.id === drag.groupId);
        const to = draft.menus.findIndex((g) => g.id === targetGroupId);
        if (from < 0 || to < 0 || from === to) return;
        const [g] = draft.menus.splice(from, 1);
        draft.menus.splice(to, 0, g);
        return;
      }
      const dst = draft.menus.find((g) => g.id === targetGroupId);
      if (!dst) return;
      if (drag.kind === "entry") {
        const src = draft.menus.find((g) => g.id === drag.groupId);
        if (!src) return;
        const idx = src.items.findIndex((e) => e.id === drag.entryId);
        if (idx < 0) return;
        const [entry] = src.items.splice(idx, 1);
        dst.items.push(entry);
        setSel({ kind: "entry", groupId: targetGroupId, entryId: entry.id });
      } else if (drag.kind === "child") {
        const src = draft.menus.find((g) => g.id === drag.groupId);
        const sub = src?.items.find((e): e is MenuSubMenuConfig => e.kind === "submenu" && e.id === drag.submenuId);
        if (!sub) return;
        const idx = sub.items.findIndex((c) => c.id === drag.itemId);
        if (idx < 0) return;
        const [child] = sub.items.splice(idx, 1);
        dst.items.push(child);
        setSel({ kind: "entry", groupId: targetGroupId, entryId: child.id });
      }
    });
    setDrag(null);
    setDropHint(null);
  };

  const handleDropOnEntry = (targetGroupId: string, targetEntryId: string) => {
    if (!drag || drag.kind === "group") return;
    updateLayout((draft) => {
      const dstGroup = draft.menus.find((g) => g.id === targetGroupId);
      if (!dstGroup) return;
      const dstIdx = dstGroup.items.findIndex((e) => e.id === targetEntryId);
      if (dstIdx < 0) return;
      const dstEntry = dstGroup.items[dstIdx];

      // Extract dragged item/entry
      let extracted: MenuEntryConfig | null = null;
      if (drag.kind === "entry") {
        if (drag.groupId === targetGroupId && drag.entryId === targetEntryId) return;
        const srcGroup = draft.menus.find((g) => g.id === drag.groupId);
        const idx = srcGroup?.items.findIndex((e) => e.id === drag.entryId) ?? -1;
        if (!srcGroup || idx < 0) return;
        // Never nest a submenu inside another submenu
        if (srcGroup.items[idx].kind === "submenu" && dstEntry.kind === "submenu") {
          const [moved] = srcGroup.items.splice(idx, 1);
          const newDstIdx = dstGroup.items.findIndex((e) => e.id === targetEntryId);
          dstGroup.items.splice(newDstIdx, 0, moved);
          setSel({ kind: "entry", groupId: targetGroupId, entryId: moved.id });
          return;
        }
        extracted = srcGroup.items.splice(idx, 1)[0];
      } else if (drag.kind === "child") {
        const srcGroup = draft.menus.find((g) => g.id === drag.groupId);
        const srcSub = srcGroup?.items.find((e): e is MenuSubMenuConfig => e.kind === "submenu" && e.id === drag.submenuId);
        const idx = srcSub?.items.findIndex((c) => c.id === drag.itemId) ?? -1;
        if (!srcSub || idx < 0) return;
        extracted = srcSub.items.splice(idx, 1)[0];
      }
      if (!extracted) return;

      // Dropping an item onto a submenu nests it inside that submenu!
      if (dstEntry.kind === "submenu" && extracted.kind === "item") {
        dstEntry.items.push(extracted);
        setSel({ kind: "child", groupId: targetGroupId, submenuId: dstEntry.id, itemId: extracted.id });
      } else {
        const newIdx = dstGroup.items.findIndex((e) => e.id === targetEntryId);
        dstGroup.items.splice(newIdx < 0 ? dstGroup.items.length : newIdx, 0, extracted);
        setSel({ kind: "entry", groupId: targetGroupId, entryId: extracted.id });
      }
    });
    setDrag(null);
    setDropHint(null);
  };

  const handleDropOnChild = (targetGroupId: string, targetSubmenuId: string, targetItemId: string) => {
    if (!drag || drag.kind === "group") return;
    updateLayout((draft) => {
      const dstGroup = draft.menus.find((g) => g.id === targetGroupId);
      const dstSub = dstGroup?.items.find((e): e is MenuSubMenuConfig => e.kind === "submenu" && e.id === targetSubmenuId);
      if (!dstSub) return;

      let movedItem: MenuItemConfig | null = null;
      if (drag.kind === "entry") {
        const srcGroup = draft.menus.find((g) => g.id === drag.groupId);
        const idx = srcGroup?.items.findIndex((e) => e.id === drag.entryId) ?? -1;
        if (!srcGroup || idx < 0 || srcGroup.items[idx].kind !== "item") return;
        movedItem = srcGroup.items.splice(idx, 1)[0] as MenuItemConfig;
      } else if (drag.kind === "child") {
        if (drag.groupId === targetGroupId && drag.submenuId === targetSubmenuId && drag.itemId === targetItemId) return;
        const srcGroup = draft.menus.find((g) => g.id === drag.groupId);
        const srcSub = srcGroup?.items.find((e): e is MenuSubMenuConfig => e.kind === "submenu" && e.id === drag.submenuId);
        const idx = srcSub?.items.findIndex((c) => c.id === drag.itemId) ?? -1;
        if (!srcSub || idx < 0) return;
        movedItem = srcSub.items.splice(idx, 1)[0];
      }
      if (!movedItem) return;
      const dstIdx = dstSub.items.findIndex((c) => c.id === targetItemId);
      dstSub.items.splice(dstIdx < 0 ? dstSub.items.length : dstIdx, 0, movedItem);
      setSel({ kind: "child", groupId: targetGroupId, submenuId: targetSubmenuId, itemId: movedItem.id });
    });
    setDrag(null);
    setDropHint(null);
  };

  const patchSelectedItem = (fn: (it: MenuItemConfig) => void) => {
    if (!sel || !selectedItem) return;
    updateLayout((draft) => {
      const g = draft.menus.find((m) => m.id === sel.groupId);
      if (!g) return;
      if (sel.kind === "entry") {
        const e = g.items.find((x) => x.id === sel.entryId);
        if (e?.kind === "item") fn(e);
      } else if (sel.kind === "child") {
        const sub = g.items.find((x): x is MenuSubMenuConfig => x.kind === "submenu" && x.id === sel.submenuId);
        const c = sub?.items.find((x) => x.id === sel.itemId);
        if (c) fn(c);
      }
    });
  };

  const deleteSelected = () => {
    if (!sel) return;
    updateLayout((draft) => {
      if (sel.kind === "group") {
        draft.menus = draft.menus.filter((g) => g.id !== sel.groupId);
      } else if (sel.kind === "entry") {
        const g = draft.menus.find((m) => m.id === sel.groupId);
        if (g) g.items = g.items.filter((e) => e.id !== sel.entryId);
      } else if (sel.kind === "child") {
        const g = draft.menus.find((m) => m.id === sel.groupId);
        const sub = g?.items.find((e): e is MenuSubMenuConfig => e.kind === "submenu" && e.id === sel.submenuId);
        if (sub) sub.items = sub.items.filter((c) => c.id !== sel.itemId);
      }
    });
    setSel(layout.menus[0] ? { kind: "group", groupId: layout.menus[0].id } : null);
  };

  const groupedTargetOptions = (
    <>
      {customTargets.length > 0 && (
        <optgroup label="Custom Pages">
          {customTargets.map((c) => (
            <option key={c.key} value={c.key}>
              {c.label}
            </option>
          ))}
        </optgroup>
      )}
      {Object.entries(CATEGORY_LABELS).map(([cat, label]) => {
        const list = BUILTIN_SCREENS.filter((s) => s.category === cat);
        if (list.length === 0) return null;
        return (
          <optgroup key={cat} label={label}>
            {list.map((s) => (
              <option key={s.key} value={s.key}>
                {s.label}
              </option>
            ))}
          </optgroup>
        );
      })}
    </>
  );

  return (
    <div className="ls-menu-builder">
      {/* LEFT PANE: MENU HIERARCHY TREE */}
      <section className="ds-card ls-tree-pane">
        <header className="ls-pane-head">
          <div>
            <h3 className="ds-card-title">Navigation Tree</h3>
            <p className="muted small">Drag to reorder or drop an item onto a sub-menu to nest it.</p>
          </div>
          <button type="button" className="small" onClick={addMenu}>
            + Menu
          </button>
        </header>

        <div className="ls-tree">
          {layout.menus.map((g, gIdx) => {
            const gActive = sel?.kind === "group" && sel.groupId === g.id;
            return (
              <div
                key={g.id}
                className={`ls-tree-group ${g.hidden ? "is-hidden" : ""} ${dropHint === `g:${g.id}` ? "is-drop" : ""}`}
                draggable
                onDragStart={(e) => {
                  e.stopPropagation();
                  setDrag({ kind: "group", groupId: g.id });
                }}
                onDragOver={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  setDropHint(`g:${g.id}`);
                }}
                onDrop={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  handleDropOnGroup(g.id);
                }}
                onDragEnd={() => {
                  setDrag(null);
                  setDropHint(null);
                }}
              >
                <div className={`ls-tree-row ls-tree-group-row ${gActive ? "active" : ""}`} onClick={() => setSel({ kind: "group", groupId: g.id })}>
                  <span className="ls-drag-grip" title="Drag menu">
                    ⋮⋮
                  </span>
                  <Icon name={g.icon} size={15} />
                  <strong className="ls-tree-label">{g.label}</strong>
                  {g.hidden && <span className="ds-tag">Hidden</span>}
                  <span className="ls-tree-count muted small">{g.items.length}</span>
                  <div className="ls-tree-btns" onClick={(e) => e.stopPropagation()}>
                    <button type="button" className="ls-mini-btn" title="Add item" onClick={() => addItemTo(g.id, "home")}>
                      +
                    </button>
                    <button type="button" className="ls-mini-btn" title="Add sub-menu" onClick={() => addSubmenu(g.id)}>
                      📁
                    </button>
                    <button type="button" className="ls-mini-btn" disabled={gIdx === 0} title="Move up" onClick={() => moveGroup(g.id, -1)}>
                      ↑
                    </button>
                    <button
                      type="button"
                      className="ls-mini-btn"
                      disabled={gIdx === layout.menus.length - 1}
                      title="Move down"
                      onClick={() => moveGroup(g.id, 1)}
                    >
                      ↓
                    </button>
                  </div>
                </div>

                <div className="ls-tree-children">
                  {g.items.length === 0 ? (
                    <div className="ls-tree-empty muted small">Drop items here or click + on the palette →</div>
                  ) : (
                    g.items.map((entry, eIdx) => {
                      const eActive = sel?.kind === "entry" && sel.groupId === g.id && sel.entryId === entry.id;
                      if (entry.kind === "submenu") {
                        return (
                          <div key={entry.id} className={`ls-tree-sub ${entry.hidden ? "is-hidden" : ""}`}>
                            <div
                              className={`ls-tree-row ls-tree-sub-row ${eActive ? "active" : ""} ${dropHint === `e:${entry.id}` ? "is-drop" : ""}`}
                              draggable
                              onDragStart={(e) => {
                                e.stopPropagation();
                                setDrag({ kind: "entry", groupId: g.id, entryId: entry.id });
                              }}
                              onDragOver={(e) => {
                                e.preventDefault();
                                e.stopPropagation();
                                setDropHint(`e:${entry.id}`);
                              }}
                              onDrop={(e) => {
                                e.preventDefault();
                                e.stopPropagation();
                                handleDropOnEntry(g.id, entry.id);
                              }}
                              onDragEnd={() => {
                                setDrag(null);
                                setDropHint(null);
                              }}
                              onClick={() => setSel({ kind: "entry", groupId: g.id, entryId: entry.id })}
                            >
                              <span className="ls-drag-grip">⋮⋮</span>
                              <Icon name={entry.icon || "folder"} size={14} />
                              <span className="ls-tree-label">
                                <strong>{entry.label}</strong>
                              </span>
                              <span className="ds-chip">Sub-menu ({entry.items.length})</span>
                              {entry.hidden && <span className="ds-tag">Hidden</span>}
                              <div className="ls-tree-btns" onClick={(e) => e.stopPropagation()}>
                                <button type="button" className="ls-mini-btn" title="Add item inside sub-menu" onClick={() => addItemTo(g.id, "home", entry.id)}>
                                  +
                                </button>
                                <button type="button" className="ls-mini-btn" disabled={eIdx === 0} onClick={() => moveEntry(g.id, entry.id, -1)}>
                                  ↑
                                </button>
                                <button
                                  type="button"
                                  className="ls-mini-btn"
                                  disabled={eIdx === g.items.length - 1}
                                  onClick={() => moveEntry(g.id, entry.id, 1)}
                                >
                                  ↓
                                </button>
                              </div>
                            </div>

                            <div className="ls-tree-sub-items">
                              {entry.items.length === 0 ? (
                                <div className="ls-tree-empty muted small">Empty sub-menu — drop items onto its header</div>
                              ) : (
                                entry.items.map((child, cIdx) => {
                                  const cActive =
                                    sel?.kind === "child" &&
                                    sel.groupId === g.id &&
                                    sel.submenuId === entry.id &&
                                    sel.itemId === child.id;
                                  return (
                                    <div
                                      key={child.id}
                                      className={`ls-tree-row ls-tree-item-row ${cActive ? "active" : ""} ${child.hidden ? "is-hidden" : ""} ${dropHint === `c:${child.id}` ? "is-drop" : ""}`}
                                      draggable
                                      onDragStart={(e) => {
                                        e.stopPropagation();
                                        setDrag({ kind: "child", groupId: g.id, submenuId: entry.id, itemId: child.id });
                                      }}
                                      onDragOver={(e) => {
                                        e.preventDefault();
                                        e.stopPropagation();
                                        setDropHint(`c:${child.id}`);
                                      }}
                                      onDrop={(e) => {
                                        e.preventDefault();
                                        e.stopPropagation();
                                        handleDropOnChild(g.id, entry.id, child.id);
                                      }}
                                      onDragEnd={() => {
                                        setDrag(null);
                                        setDropHint(null);
                                      }}
                                      onClick={() => setSel({ kind: "child", groupId: g.id, submenuId: entry.id, itemId: child.id })}
                                    >
                                      <span className="ls-drag-grip">⋮⋮</span>
                                      <Icon name={child.icon ?? iconForTarget(child.target, layout)} size={14} />
                                      <span className="ls-tree-label">{child.label || labelForTarget(child.target, layout)}</span>
                                      {child.target.startsWith("custom:") && <span className="ds-tag changed">Custom</span>}
                                      {child.subtabs && child.subtabs.length > 1 && <span className="ds-chip">{child.subtabs.length} tabs</span>}
                                      {child.hidden && <span className="ds-tag">Hidden</span>}
                                      <div className="ls-tree-btns" onClick={(e) => e.stopPropagation()}>
                                        <button type="button" className="ls-mini-btn" disabled={cIdx === 0} onClick={() => moveChild(g.id, entry.id, child.id, -1)}>
                                          ↑
                                        </button>
                                        <button
                                          type="button"
                                          className="ls-mini-btn"
                                          disabled={cIdx === entry.items.length - 1}
                                          onClick={() => moveChild(g.id, entry.id, child.id, 1)}
                                        >
                                          ↓
                                        </button>
                                      </div>
                                    </div>
                                  );
                                })
                              )}
                            </div>
                          </div>
                        );
                      }

                      return (
                        <div
                          key={entry.id}
                          className={`ls-tree-row ls-tree-item-row ${eActive ? "active" : ""} ${entry.hidden ? "is-hidden" : ""} ${dropHint === `e:${entry.id}` ? "is-drop" : ""}`}
                          draggable
                          onDragStart={(e) => {
                            e.stopPropagation();
                            setDrag({ kind: "entry", groupId: g.id, entryId: entry.id });
                          }}
                          onDragOver={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            setDropHint(`e:${entry.id}`);
                          }}
                          onDrop={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            handleDropOnEntry(g.id, entry.id);
                          }}
                          onDragEnd={() => {
                            setDrag(null);
                            setDropHint(null);
                          }}
                          onClick={() => setSel({ kind: "entry", groupId: g.id, entryId: entry.id })}
                        >
                          <span className="ls-drag-grip">⋮⋮</span>
                          <Icon name={entry.icon ?? iconForTarget(entry.target, layout)} size={14} />
                          <span className="ls-tree-label">{entry.label || labelForTarget(entry.target, layout)}</span>
                          {entry.target.startsWith("custom:") && <span className="ds-tag changed">Custom</span>}
                          {entry.subtabs && entry.subtabs.length > 1 && <span className="ds-chip">{entry.subtabs.length} tabs</span>}
                          {entry.hidden && <span className="ds-tag">Hidden</span>}
                          <div className="ls-tree-btns" onClick={(e) => e.stopPropagation()}>
                            <button type="button" className="ls-mini-btn" disabled={eIdx === 0} onClick={() => moveEntry(g.id, entry.id, -1)}>
                              ↑
                            </button>
                            <button
                              type="button"
                              className="ls-mini-btn"
                              disabled={eIdx === g.items.length - 1}
                              onClick={() => moveEntry(g.id, entry.id, 1)}
                            >
                              ↓
                            </button>
                          </div>
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* CENTER PANE: SELECTED MENU / SUB-MENU / ITEM INSPECTOR */}
      <section className="ds-card ls-inspector-pane">
        {!sel && (
          <div className="ds-empty">
            <p className="muted">Select a menu, sub-menu, or item on the left to inspect and edit it.</p>
          </div>
        )}

        {sel?.kind === "group" && selectedGroup && (
          <div className="lp-mod-form">
            <div className="spread">
              <h3 className="ds-card-title">Edit Menu</h3>
              <button type="button" className="danger small" onClick={deleteSelected} disabled={layout.menus.length <= 1}>
                Delete menu
              </button>
            </div>
            <label className="lp-field">
              <span className="lp-field-label">Menu label</span>
              <input
                value={selectedGroup.label}
                onChange={(e) =>
                  updateLayout((draft) => {
                    const g = draft.menus.find((m) => m.id === selectedGroup.id);
                    if (g) g.label = e.target.value;
                  })
                }
              />
            </label>
            <div className="lp-field">
              <span className="lp-field-label">Icon</span>
              <IconPicker
                value={selectedGroup.icon}
                onChange={(icon) =>
                  updateLayout((draft) => {
                    const g = draft.menus.find((m) => m.id === selectedGroup.id);
                    if (g) g.icon = icon;
                  })
                }
              />
            </div>
            <label className="lp-field">
              <span className="lp-field-label">Hover description</span>
              <input
                value={selectedGroup.tip}
                onChange={(e) =>
                  updateLayout((draft) => {
                    const g = draft.menus.find((m) => m.id === selectedGroup.id);
                    if (g) g.tip = e.target.value;
                  })
                }
              />
            </label>
            <label className="check small">
              <input
                type="checkbox"
                checked={!!selectedGroup.hidden}
                onChange={(e) =>
                  updateLayout((draft) => {
                    const g = draft.menus.find((m) => m.id === selectedGroup.id);
                    if (g) g.hidden = e.target.checked;
                  })
                }
              />
              Hide this entire menu from the sidebar
            </label>
            <div className="row tight" style={{ marginTop: 6 }}>
              <button type="button" className="secondary small" onClick={() => addItemTo(selectedGroup.id, "home")}>
                + Add item
              </button>
              <button type="button" className="secondary small" onClick={() => addSubmenu(selectedGroup.id)}>
                + Add sub-menu
              </button>
            </div>
          </div>
        )}

        {sel?.kind === "entry" && selectedSubmenu && selectedGroup && (
          <div className="lp-mod-form">
            <div className="spread">
              <h3 className="ds-card-title">Edit Sub-menu</h3>
              <button type="button" className="danger small" onClick={deleteSelected}>
                Delete sub-menu
              </button>
            </div>
            <label className="lp-field">
              <span className="lp-field-label">Sub-menu label</span>
              <input
                value={selectedSubmenu.label}
                onChange={(e) =>
                  updateLayout((draft) => {
                    const g = draft.menus.find((m) => m.id === selectedGroup.id);
                    const sub = g?.items.find((x): x is MenuSubMenuConfig => x.kind === "submenu" && x.id === selectedSubmenu.id);
                    if (sub) sub.label = e.target.value;
                  })
                }
              />
            </label>
            <div className="lp-field">
              <span className="lp-field-label">Icon</span>
              <IconPicker
                value={selectedSubmenu.icon}
                onChange={(icon) =>
                  updateLayout((draft) => {
                    const g = draft.menus.find((m) => m.id === selectedGroup.id);
                    const sub = g?.items.find((x): x is MenuSubMenuConfig => x.kind === "submenu" && x.id === selectedSubmenu.id);
                    if (sub) sub.icon = icon;
                  })
                }
              />
            </div>
            <label className="lp-field">
              <span className="lp-field-label">Hover description</span>
              <input
                value={selectedSubmenu.tip ?? ""}
                onChange={(e) =>
                  updateLayout((draft) => {
                    const g = draft.menus.find((m) => m.id === selectedGroup.id);
                    const sub = g?.items.find((x): x is MenuSubMenuConfig => x.kind === "submenu" && x.id === selectedSubmenu.id);
                    if (sub) sub.tip = e.target.value;
                  })
                }
              />
            </label>
            <div className="lp-field-row">
              <label className="check small">
                <input
                  type="checkbox"
                  checked={!!selectedSubmenu.defaultOpen}
                  onChange={(e) =>
                    updateLayout((draft) => {
                      const g = draft.menus.find((m) => m.id === selectedGroup.id);
                      const sub = g?.items.find((x): x is MenuSubMenuConfig => x.kind === "submenu" && x.id === selectedSubmenu.id);
                      if (sub) sub.defaultOpen = e.target.checked;
                    })
                  }
                />
                Start expanded
              </label>
              <label className="check small">
                <input
                  type="checkbox"
                  checked={!!selectedSubmenu.hidden}
                  onChange={(e) =>
                    updateLayout((draft) => {
                      const g = draft.menus.find((m) => m.id === selectedGroup.id);
                      const sub = g?.items.find((x): x is MenuSubMenuConfig => x.kind === "submenu" && x.id === selectedSubmenu.id);
                      if (sub) sub.hidden = e.target.checked;
                    })
                  }
                />
                Hidden
              </label>
            </div>
            <button type="button" className="secondary small" onClick={() => addItemTo(selectedGroup.id, "home", selectedSubmenu.id)}>
              + Add child item
            </button>
          </div>
        )}

        {selectedItem && selectedGroup && (
          <div className="lp-mod-form">
            <div className="spread">
              <h3 className="ds-card-title">Edit Menu Item</h3>
              <button type="button" className="danger small" onClick={deleteSelected}>
                Remove item
              </button>
            </div>

            <label className="lp-field">
              <span className="lp-field-label">Target screen or custom page</span>
              <select
                value={selectedItem.target}
                onChange={(e) => {
                  const target = e.target.value;
                  patchSelectedItem((it) => {
                    it.target = target;
                    if (!it.label || it.label === labelForTarget(selectedItem.target, layout)) {
                      it.label = labelForTarget(target, layout);
                    }
                    it.icon = iconForTarget(target, layout);
                    if (it.subtabs && it.subtabs.length > 0) {
                      it.subtabs[0] = { ...it.subtabs[0], target };
                    }
                  });
                }}
              >
                {groupedTargetOptions}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Display label</span>
              <input
                value={selectedItem.label ?? ""}
                placeholder={labelForTarget(selectedItem.target, layout)}
                onChange={(e) => patchSelectedItem((it) => { it.label = e.target.value || undefined; })}
              />
            </label>

            <div className="lp-field">
              <span className="lp-field-label">Icon</span>
              <IconPicker
                value={selectedItem.icon ?? iconForTarget(selectedItem.target, layout)}
                onChange={(icon) => patchSelectedItem((it) => { it.icon = icon; })}
              />
            </div>

            <label className="lp-field">
              <span className="lp-field-label">Tooltip</span>
              <input
                value={selectedItem.tip ?? ""}
                placeholder="Default screen tooltip"
                onChange={(e) => patchSelectedItem((it) => { it.tip = e.target.value || undefined; })}
              />
            </label>

            <label className="check small">
              <input
                type="checkbox"
                checked={!!selectedItem.hidden}
                onChange={(e) => patchSelectedItem((it) => { it.hidden = e.target.checked; })}
              />
              Hide from sidebar (still searchable via Ctrl+K)
            </label>

            {/* Hub Sub-tabs editor */}
            <div className="ls-subtabs-box">
              <div className="spread">
                <div>
                  <span className="lp-field-label">Horizontal Header Sub-tabs (Hub)</span>
                  <div className="muted small">Group multiple screens or custom pages into top tabs under this item.</div>
                </div>
                <button
                  type="button"
                  className="secondary small"
                  onClick={() =>
                    patchSelectedItem((it) => {
                      if (!it.subtabs || it.subtabs.length === 0) {
                        it.subtabs = [
                          { target: it.target, label: it.label || labelForTarget(it.target, layout) },
                          { target: "page:medical", label: "Medical" },
                        ];
                      } else {
                        it.subtabs.push({ target: "squad", label: "Squad" });
                      }
                    })
                  }
                >
                  + Sub-tab
                </button>
              </div>

              {selectedItem.subtabs && selectedItem.subtabs.length > 0 && (
                <div className="ls-subtab-list">
                  {selectedItem.subtabs.map((st, sIdx) => (
                    <div key={`${st.target}-${sIdx}`} className="ls-subtab-row">
                      <select
                        value={st.target}
                        onChange={(e) =>
                          patchSelectedItem((it) => {
                            if (!it.subtabs) return;
                            const nextTarget = e.target.value;
                            it.subtabs[sIdx] = {
                              ...it.subtabs[sIdx],
                              target: nextTarget,
                              label: labelForTarget(nextTarget, layout),
                            };
                            if (sIdx === 0) it.target = nextTarget;
                          })
                        }
                      >
                        {groupedTargetOptions}
                      </select>
                      <input
                        value={st.label ?? ""}
                        placeholder="Tab label"
                        onChange={(e) =>
                          patchSelectedItem((it) => {
                            if (!it.subtabs) return;
                            it.subtabs[sIdx] = { ...it.subtabs[sIdx], label: e.target.value || undefined };
                          })
                        }
                      />
                      <button
                        type="button"
                        className="ls-mini-btn"
                        disabled={sIdx === 0}
                        onClick={() =>
                          patchSelectedItem((it) => {
                            if (!it.subtabs || sIdx === 0) return;
                            [it.subtabs[sIdx - 1], it.subtabs[sIdx]] = [it.subtabs[sIdx], it.subtabs[sIdx - 1]];
                            it.target = it.subtabs[0].target;
                          })
                        }
                      >
                        ↑
                      </button>
                      <button
                        type="button"
                        className="ls-mini-btn"
                        disabled={sIdx === selectedItem.subtabs!.length - 1}
                        onClick={() =>
                          patchSelectedItem((it) => {
                            if (!it.subtabs || sIdx >= it.subtabs.length - 1) return;
                            [it.subtabs[sIdx + 1], it.subtabs[sIdx]] = [it.subtabs[sIdx], it.subtabs[sIdx + 1]];
                            it.target = it.subtabs[0].target;
                          })
                        }
                      >
                        ↓
                      </button>
                      <button
                        type="button"
                        className="ls-mini-btn danger"
                        title="Remove sub-tab"
                        onClick={() =>
                          patchSelectedItem((it) => {
                            if (!it.subtabs) return;
                            it.subtabs = it.subtabs.filter((_, i) => i !== sIdx);
                            if (it.subtabs.length <= 1) {
                              if (it.subtabs[0]) it.target = it.subtabs[0].target;
                              it.subtabs = undefined;
                            } else {
                              it.target = it.subtabs[0].target;
                            }
                          })
                        }
                      >
                        ×
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}
      </section>

      {/* RIGHT PANE: SCREENS & CUSTOM PAGES PALETTE */}
      <section className="ds-card ls-palette-pane">
        <header className="ls-pane-head">
          <div>
            <h3 className="ds-card-title">Screen Library</h3>
            <p className="muted small">
              Click <strong>+</strong> to add into{" "}
              <strong>
                {selectedSubmenu
                  ? selectedSubmenu.label
                  : selectedGroup
                    ? selectedGroup.label
                    : "first menu"}
              </strong>
              .
            </p>
          </div>
        </header>

        <input
          value={paletteQuery}
          onChange={(e) => setPaletteQuery(e.target.value)}
          placeholder="Search screens or custom pages…"
        />

        <div className="ds-segment" role="tablist">
          <button type="button" className={paletteFilter === "all" ? "active" : ""} onClick={() => setPaletteFilter("all")}>
            All
          </button>
          <button
            type="button"
            className={paletteFilter === "unplaced" ? "active" : ""}
            onClick={() => setPaletteFilter("unplaced")}
          >
            Unplaced
          </button>
          <button type="button" className={paletteFilter === "custom" ? "active" : ""} onClick={() => setPaletteFilter("custom")}>
            Custom ({customTargets.length})
          </button>
        </div>

        <div className="ls-palette-list">
          {paletteItems.map((p) => {
            const placed = placedTargets.has(p.key);
            return (
              <div key={p.key} className={`ls-palette-row ${placed ? "is-placed" : ""}`}>
                <Icon name={p.icon} size={14} />
                <div className="ls-palette-info">
                  <strong>{p.label}</strong>
                  <small className="muted">{p.category === "custom" ? "Custom page" : CATEGORY_LABELS[p.category] ?? p.category}</small>
                </div>
                {placed && <span className="ds-chip">Placed</span>}
                <button
                  type="button"
                  className="secondary small ls-palette-add"
                  onClick={() => quickAddFromPalette(p.key)}
                  title={`Add ${p.label} to menu`}
                >
                  +
                </button>
              </div>
            );
          })}
          {paletteItems.length === 0 && <p className="muted small">No screens match this filter.</p>}
        </div>
      </section>
    </div>
  );
}
