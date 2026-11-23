import { useEffect, useMemo, useState } from "react";
import type { NavGroup, NavItem } from "../screens/career/nav";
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
 * The career menu down the side (or across the top). Simple menu: one group
 * open at a time, its everyday screens listed and the rest under More. Full
 * menu: every group open with every screen. Pinned screens sit on top, and
 * "Go to" (Ctrl+K) searches every screen by name.
 */
export default function SideMenu({ groups, tab, onGo, onFind }: { groups: NavGroup[]; tab: Tab; onGo: (t: Tab) => void; onFind: () => void }) {
  const [prefs, savePrefs] = usePrefs();
  const simple = prefs.menu !== "full";
  const home = useMemo(() => groups.find((g) => g.items.some((i) => i.key === tab))?.key ?? null, [groups, tab]);
  const [open, setOpen] = useState<string | null>(home);
  const [more, setMore] = useState<Set<string>>(new Set());
  // Moving to another screen opens its group (and its More, if it lives there).
  useEffect(() => {
    if (!home) return;
    setOpen(home);
    const g = groups.find((x) => x.key === home);
    if (g?.items.find((i) => i.key === tab)?.more) setMore((m) => (m.has(home) ? m : new Set(m).add(home)));
  }, [home, tab]); // eslint-disable-line react-hooks/exhaustive-deps

  const all = useMemo(() => groups.flatMap((g) => g.items), [groups]);
  const pins = prefs.pins.map((k) => all.find((i) => i.key === k)).filter((i): i is NavItem => !!i);
  const pinned = new Set(prefs.pins);
  const togglePin = (key: string) =>
    savePrefs({ ...prefs, pins: pinned.has(key) ? prefs.pins.filter((k) => k !== key) : [...prefs.pins, key].slice(-12) });

  const tipFor = (it: NavItem) => (goKeyFor(it.key) ? `${it.tip} (G then ${goKeyFor(it.key)!.toUpperCase()})` : it.tip);

  const row = (it: NavItem, where: string) => (
    <li key={`${where}-${it.key}`} className={`nav-row ${pinned.has(it.key) ? "pinned" : ""}`}>
      <button className={`nav ${tab === it.key ? "active" : ""}`} onClick={() => onGo(it.key)} data-tip={tipFor(it)} aria-label={it.label} aria-current={tab === it.key ? "page" : undefined}>
        <Icon name={it.key} />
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
          <ul>{pins.map((it) => row(it, "pin"))}</ul>
        </div>
      )}
      {groups.map((g) => {
        const isOpen = !simple || open === g.key;
        const main = simple ? g.items.filter((i) => !i.more) : g.items;
        const extra = simple ? g.items.filter((i) => i.more) : [];
        const moreOpen = more.has(g.key);
        const current = g.key === home;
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
                <ul>{main.map((it) => row(it, g.key))}</ul>
                {extra.length > 0 && moreOpen && <ul className="nav-more-items">{extra.map((it) => row(it, `${g.key}-more`))}</ul>}
                {extra.length > 0 && (
                  <button
                    className="nav-more"
                    onClick={() =>
                      setMore((m) => {
                        const n = new Set(m);
                        if (n.has(g.key)) n.delete(g.key);
                        else n.add(g.key);
                        return n;
                      })
                    }
                    aria-expanded={moreOpen}
                    data-tip={`${moreOpen ? "Hide" : "Show"} the rest of ${g.label}: ${extra.map((i) => i.label).join(", ")}`}
                  >
                    <span className="nav-label">{moreOpen ? "Less" : `More (${extra.length})`}</span>
                    {!moreOpen && badgeSum(extra) && <span className="badge">{badgeSum(extra)}</span>}
                  </button>
                )}
              </div>
            )}
          </div>
        );
      })}
      <div className="menu-mode" role="group" aria-label="Menu">
        <button className={simple ? "on" : ""} onClick={() => savePrefs({ ...prefs, menu: "simple" })} aria-pressed={simple} data-tip="Simple menu: one group open at a time, rarer screens under More">
          Simple
        </button>
        <button className={!simple ? "on" : ""} onClick={() => savePrefs({ ...prefs, menu: "full" })} aria-pressed={!simple} data-tip="Full menu: every screen listed">
          Full
        </button>
      </div>
    </nav>
  );
}
