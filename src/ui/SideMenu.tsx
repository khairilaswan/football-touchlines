import { useEffect, useMemo, useState } from "react";
import { allNavScreens, itemOwnsTab, type NavGroup, type NavItem } from "../screens/career/nav";
import type { Tab } from "../screens/career/CareerScreen";
import { goKeyFor } from "../shortcuts/keys";
import Icon from "./icons";
import { usePrefs } from "./prefs";
import "./menu.css";

const badgeSum = (items: NavItem[]) => {
  const n = items.reduce((s, i) => s + (Number(i.badge) || 0), 0);
  return n > 0 ? String(Math.min(n, 99)) : undefined;
};

/**
 * The 6-pillar career menu down the side (or across the top).
 * Clean mode: one pillar open at a time. Full mode: all 6 pillars expanded.
 * Sub-pages live as horizontal tabs inside each hub screen, so there are no
 * hidden "More" drawers. Pinned screens sit at the top, and Ctrl+K finds any
 * screen or sub-tab by name.
 */
export default function SideMenu({ groups, tab, onGo, onFind }: { groups: NavGroup[]; tab: Tab; onGo: (t: Tab) => void; onFind: () => void }) {
  const [prefs, savePrefs] = usePrefs();
  const simple = prefs.menu !== "full";
  const activeGroup = useMemo(() => groups.find((g) => g.items.some((i) => itemOwnsTab(i, tab)))?.key ?? null, [groups, tab]);
  const [open, setOpen] = useState<string | null>(activeGroup);

  useEffect(() => {
    if (activeGroup) setOpen(activeGroup);
  }, [activeGroup, tab]);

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

  const renderHubRow = (it: NavItem, where: string) => {
    const active = itemOwnsTab(it, tab);
    return (
      <li key={`${where}-${it.key}`} className={`nav-row ${pinned.has(it.key) ? "pinned" : ""}`}>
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
        <button
          className="nav-pin"
          onClick={() => togglePin(it.key)}
          aria-label={pinned.has(it.key) ? `Unpin ${it.label}` : `Pin ${it.label} to the top of the menu`}
          data-tip={pinned.has(it.key) ? "Unpin from the top of the menu" : "Pin to the top of the menu"}
          aria-pressed={pinned.has(it.key)}
        >
          <Icon name="tool:pin" size={13} />
        </button>
      </li>
    );
  };

  return (
    <nav className={`nav-groups ${simple ? "menu-simple" : "menu-full"}`} aria-label="Game menu">
      <button className="nav-find" onClick={onFind} data-tip="Find any screen by name, or ask the assistant (Ctrl+K)" aria-label="Go to a screen (Ctrl+K)">
        <Icon name="tool:search" size={15} />
        <span className="nav-label">Go to…</span>
        <kbd>Ctrl K</kbd>
      </button>
      {pins.length > 0 && (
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
      {groups.map((g) => {
        const isOpen = !simple || open === g.key;
        const current = g.key === activeGroup;
        return (
          <div key={g.key} className={`nav-group ${isOpen ? "open" : "closed"} ${current ? "current" : ""}`}>
            {simple ? (
              <button
                className={`nav nav-head ${current ? "here" : ""}`}
                onClick={() => {
                  if (isOpen && current) setOpen(null);
                  else if (current) setOpen(g.key);
                  else onGo(g.items[0].key);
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
            {isOpen && (
              <div className="nav-items">
                <ul>{g.items.map((it) => renderHubRow(it, g.key))}</ul>
              </div>
            )}
          </div>
        );
      })}
      <div className="menu-mode" role="group" aria-label="Menu">
        <button className={simple ? "on" : ""} onClick={() => savePrefs({ ...prefs, menu: "simple" })} aria-pressed={simple} data-tip="Focused menu: one category open at a time">
          Focused
        </button>
        <button className={!simple ? "on" : ""} onClick={() => savePrefs({ ...prefs, menu: "full" })} aria-pressed={!simple} data-tip="Expanded menu: all 6 categories open">
          Expanded
        </button>
      </div>
    </nav>
  );
}
