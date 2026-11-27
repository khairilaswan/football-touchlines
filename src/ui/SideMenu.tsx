import { useEffect, useMemo, useState } from "react";
import { makeId } from "../layout/catalog";
import { updateLayout } from "../layout/store";
import type { ShellConfig } from "../layout/types";
import { allNavScreens, firstLeafKey, itemOwnsTab, type NavGroup, type NavItem } from "../screens/career/nav";
import type { Tab } from "../screens/career/CareerScreen";
import { goKeyFor } from "../shortcuts/keys";
import Icon from "./icons";
import { usePrefs } from "./prefs";
import "./menu.css";

function badgeSum(items: NavItem[]): string | undefined {
  let n = 0;
  for (const i of items) {
    n += Number(i.badge) || 0;
  }
  return n > 0 ? String(Math.min(n, 99)) : undefined;
}

/**
 * The customizable career menu down the side (or across the top).
 * Supports top-level Menus, collapsible nested Sub-menus, hub Items with
 * horizontal sub-tabs, custom pages, pinned screens, and optional developer
 * Live Edit controls (only visible when explicitly turned ON in Dev Studio).
 */
export default function SideMenu({
  groups,
  tab,
  onGo,
  onFind,
  shell,
  liveEdit = false,
  onOpenMenuBuilder,
}: {
  groups: NavGroup[];
  tab: Tab;
  onGo: (t: Tab) => void;
  onFind: () => void;
  shell?: ShellConfig;
  liveEdit?: boolean;
  onOpenMenuBuilder?: () => void;
}) {
  const [prefs, savePrefs] = usePrefs();
  const effectiveMenu = shell && shell.menuMode !== "inherit" ? shell.menuMode : prefs.menu;
  const simple = effectiveMenu !== "full";

  const showSearch = shell ? shell.showSearch : true;
  const showPins = shell ? shell.showPins : true;
  const showModeSwitch = shell ? shell.showMenuModeSwitch && shell.menuMode === "inherit" : true;

  const activeGroup = useMemo(() => groups.find((g) => g.items.some((i) => itemOwnsTab(i, tab)))?.key ?? null, [groups, tab]);
  const [open, setOpen] = useState<string | null>(activeGroup);
  const [openSubs, setOpenSubs] = useState<Record<string, boolean>>({});
  const [renamingGroup, setRenamingGroup] = useState<string | null>(null);
  const [renameText, setRenameText] = useState("");

  useEffect(() => {
    if (activeGroup) setOpen(activeGroup);
  }, [activeGroup, tab]);

  // Auto-open any sub-menu that owns the active tab or defaults to open.
  useEffect(() => {
    setOpenSubs((prev) => {
      let changed = false;
      const next = { ...prev };
      for (const g of groups) {
        for (const it of g.items) {
          if (it.children && it.children.length > 0) {
            const subKey = it.id ?? `${g.key}:${it.label}`;
            if (!(subKey in next) && it.defaultOpen) {
              next[subKey] = true;
              changed = true;
            }
            if (itemOwnsTab(it, tab) && !next[subKey]) {
              next[subKey] = true;
              changed = true;
            }
          }
        }
      }
      return changed ? next : prev;
    });
  }, [groups, tab]);

  const flat = useMemo(() => allNavScreens(groups), [groups]);
  const pins = useMemo(
    () =>
      prefs.pins
        .map((k) => flat.find((s) => s.key === k))
        .filter((s): s is NonNullable<typeof s> => !!s),
    [prefs.pins, flat],
  );
  const pinned = new Set(prefs.pins);
  const togglePin = (key: string) =>
    savePrefs({ ...prefs, pins: pinned.has(key) ? prefs.pins.filter((k) => k !== key) : [...prefs.pins, key].slice(-12) });

  const tipFor = (key: Tab, tip: string) => (goKeyFor(key) ? `${tip} (G then ${goKeyFor(key)!.toUpperCase()})` : tip);

  const moveGroup = (groupId: string, delta: -1 | 1) => {
    updateLayout((draft) => {
      const idx = draft.menus.findIndex((m) => m.id === groupId);
      const t = idx + delta;
      if (idx < 0 || t < 0 || t >= draft.menus.length) return;
      [draft.menus[idx], draft.menus[t]] = [draft.menus[t], draft.menus[idx]];
    });
  };

  const commitRenameGroup = (groupId: string) => {
    const label = renameText.trim();
    if (label) {
      updateLayout((draft) => {
        const g = draft.menus.find((m) => m.id === groupId);
        if (g) g.label = label;
      });
    }
    setRenamingGroup(null);
  };

  const addQuickMenu = () => {
    const id = makeId("menu");
    updateLayout((draft) => {
      draft.menus.push({
        id,
        label: `Menu ${draft.menus.length + 1}`,
        icon: "grid",
        tip: "Custom menu",
        items: [{ kind: "item", id: makeId("itm"), target: "home", label: "Home", icon: "home" }],
      });
    });
    setOpen(id);
  };

  const renderLeafRow = (it: NavItem, where: string) => {
    const active = itemOwnsTab(it, tab);
    return (
      <li key={`${where}-${it.id ?? it.key}`} className={`nav-row ${pinned.has(it.key) ? "pinned" : ""}`}>
        <button
          className={`nav ${active ? "active" : ""}`}
          onClick={() => onGo(it.key)}
          data-tip={tipFor(it.key, it.tip)}
          aria-label={it.label}
          aria-current={active ? "page" : undefined}
        >
          <Icon name={it.icon ?? it.key} />
          <span className="nav-label">{it.label}</span>
          {it.badge && <span className="badge">{it.badge}</span>}
        </button>
        {showPins && (
          <button
            className="nav-pin"
            onClick={() => togglePin(it.key)}
            aria-label={pinned.has(it.key) ? `Unpin ${it.label}` : `Pin ${it.label} to the top of the menu`}
            data-tip={pinned.has(it.key) ? "Unpin from the top of the menu" : "Pin to the top of the menu"}
            aria-pressed={pinned.has(it.key)}
          >
            <Icon name="tool:pin" size={13} />
          </button>
        )}
      </li>
    );
  };

  const renderEntry = (it: NavItem, where: string) => {
    if (it.children && it.children.length > 0) {
      const subKey = it.id ?? `${where}:${it.label}`;
      const subOpen = !!openSubs[subKey];
      const active = itemOwnsTab(it, tab);
      return (
        <li key={`sub-${subKey}`} className={`nav-submenu ${subOpen ? "open" : "closed"} ${active ? "has-active" : ""}`}>
          <button
            className={`nav nav-subhead ${active ? "here" : ""}`}
            onClick={() => setOpenSubs((prev) => ({ ...prev, [subKey]: !prev[subKey] }))}
            data-tip={it.tip}
            aria-expanded={subOpen}
            aria-label={it.label}
          >
            <Icon name={it.icon ?? "folder"} />
            <span className="nav-label">{it.label}</span>
            {!subOpen && it.badge && <span className="badge">{it.badge}</span>}
            <span className="nav-chev" aria-hidden>
              ›
            </span>
          </button>
          {subOpen && (
            <ul className="nav-subitems">
              {it.children.map((child) => renderLeafRow(child, `${where}-${subKey}`))}
            </ul>
          )}
        </li>
      );
    }
    return renderLeafRow(it, where);
  };

  return (
    <nav className={`nav-groups ${simple ? "menu-simple" : "menu-full"} ${liveEdit ? "nav-live-edit" : ""}`} aria-label="Game menu">
      {showSearch && (
        <button className="nav-find" onClick={onFind} data-tip="Find any screen by name, or ask the assistant (Ctrl+K)" aria-label="Go to a screen (Ctrl+K)">
          <Icon name="tool:search" size={15} />
          <span className="nav-label">Go to…</span>
          <kbd>Ctrl K</kbd>
        </button>
      )}
      {showPins && pins.length > 0 && (
        <div className="nav-group nav-pins">
          <div className="nav-group-label">Pinned</div>
          <ul>
            {pins.map((s) => (
              <li key={`pin-${s.key}`} className="nav-row pinned">
                <button
                  className={`nav ${tab === s.key ? "active" : ""}`}
                  onClick={() => onGo(s.key)}
                  data-tip={tipFor(s.key, s.tip)}
                  aria-label={s.label}
                  aria-current={tab === s.key ? "page" : undefined}
                >
                  <Icon name={s.icon} />
                  <span className="nav-label">{s.label}</span>
                  {s.badge && <span className="badge">{s.badge}</span>}
                </button>
                <button
                  className="nav-pin"
                  onClick={() => togglePin(s.key)}
                  aria-label={`Unpin ${s.label}`}
                  data-tip="Unpin from the top of the menu"
                  aria-pressed
                >
                  <Icon name="tool:pin" size={13} />
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
      {groups.map((g, gIdx) => {
        const isOpen = !simple || open === g.key;
        const current = g.key === activeGroup;
        const isRenaming = liveEdit && renamingGroup === g.key;
        return (
          <div key={g.key} className={`nav-group ${isOpen ? "open" : "closed"} ${current ? "current" : ""}`}>
            <div className="nav-group-head-wrap">
              {isRenaming ? (
                <input
                  className="nav-inline-rename"
                  value={renameText}
                  autoFocus
                  onChange={(e) => setRenameText(e.target.value)}
                  onBlur={() => commitRenameGroup(g.key)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") commitRenameGroup(g.key);
                    if (e.key === "Escape") setRenamingGroup(null);
                  }}
                />
              ) : simple ? (
                <button
                  className={`nav nav-head ${current ? "here" : ""}`}
                  onClick={() => {
                    if (isOpen && current) setOpen(null);
                    else if (current) setOpen(g.key);
                    else if (g.items[0]) onGo(firstLeafKey(g.items[0]));
                    else setOpen(g.key);
                  }}
                  data-tip={g.tip}
                  aria-expanded={isOpen}
                  aria-label={g.label}
                >
                  <Icon name={g.icon} />
                  <span className="nav-label">{g.label}</span>
                  {!isOpen && badgeSum(g.items) && <span className="badge">{badgeSum(g.items)}</span>}
                  <span className="nav-chev" aria-hidden>
                    ›
                  </span>
                </button>
              ) : (
                <div className="nav-group-label" data-tip={g.tip}>
                  {g.label}
                </div>
              )}

              {liveEdit && !isRenaming && (
                <span className="nav-live-btns">
                  <button
                    type="button"
                    title="Move menu up"
                    disabled={gIdx === 0}
                    onClick={(e) => {
                      e.stopPropagation();
                      moveGroup(g.key, -1);
                    }}
                  >
                    ↑
                  </button>
                  <button
                    type="button"
                    title="Move menu down"
                    disabled={gIdx === groups.length - 1}
                    onClick={(e) => {
                      e.stopPropagation();
                      moveGroup(g.key, 1);
                    }}
                  >
                    ↓
                  </button>
                  <button
                    type="button"
                    title="Rename menu"
                    onClick={(e) => {
                      e.stopPropagation();
                      setRenamingGroup(g.key);
                      setRenameText(g.label);
                    }}
                  >
                    ✎
                  </button>
                </span>
              )}
            </div>

            {isOpen && (
              <div className="nav-items">
                <ul>{g.items.map((it) => renderEntry(it, g.key))}</ul>
              </div>
            )}
          </div>
        );
      })}

      {liveEdit && (
        <div className="nav-live-footer">
          <button type="button" onClick={addQuickMenu}>
            + Menu
          </button>
          {onOpenMenuBuilder && (
            <button type="button" onClick={onOpenMenuBuilder}>
              Edit Tree
            </button>
          )}
        </div>
      )}

      {showModeSwitch && (
        <div className="menu-mode" role="group" aria-label="Menu">
          <button className={simple ? "on" : ""} onClick={() => savePrefs({ ...prefs, menu: "simple" })} aria-pressed={simple} data-tip="Focused menu: one category open at a time">
            Focused
          </button>
          <button className={!simple ? "on" : ""} onClick={() => savePrefs({ ...prefs, menu: "full" })} aria-pressed={!simple} data-tip="Expanded menu: all categories open">
            Expanded
          </button>
        </div>
      )}
    </nav>
  );
}
