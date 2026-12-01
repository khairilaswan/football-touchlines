import { useEffect, useMemo, useRef, useState } from "react";
import { allNavScreens, type NavGroup } from "../screens/career/nav";
import type { Tab } from "../screens/career/CareerScreen";
import Icon from "./icons";
import { usePrefs } from "./prefs";

/** One thing Go to can open: a screen on the menu or a tool. */
export interface GoToEntry {
  key: string;
  label: string;
  /** Where it sits, e.g. "Team › Squad" or "Club › Finances". */
  where: string;
  tip: string;
  icon: string;
  badge?: string;
  run: () => void;
}

const RECENT = "fsw.recent";

/** The screens visited lately, newest first (kept between sessions, for Go to). */
export function useRecentScreens(tab: string): string[] {
  const [recent, setRecent] = useState<string[]>(() => {
    try {
      const v = JSON.parse(localStorage.getItem(RECENT) ?? "[]");
      return Array.isArray(v) ? v.filter((x) => typeof x === "string").slice(0, 8) : [];
    } catch {
      return [];
    }
  });
  useEffect(() => {
    setRecent((r) => {
      const next = [tab, ...r.filter((k) => k !== tab)].slice(0, 8);
      localStorage.setItem(RECENT, JSON.stringify(next));
      return next;
    });
  }, [tab]);
  return recent;
}

/** Other words people use for a screen, so "injuries" finds the Medical centre. */
const WORDS: Record<string, string> = {
  home: "today dashboard desk overview summary",
  schedule: "diary planner meetings routines location where am i today",
  inbox: "messages mail email letters decisions",
  contacts: "talk call phone chat speak people meet",
  "page:grapevine": "around gossip nights out where is everyone free time",
  profile: "me my reputation bio career",
  job: "decisions role",
  "page:jobs": "vacancies apply new job sacked",
  squad: "players team roster first team",
  dynamics: "dressing room happiness morale hierarchy cliques promises free will pulse",
  states: "form pds performance dynamics mood",
  "page:medical": "injuries injured physio treatment fitness",
  academy: "youth kids juniors under 18 intake",
  "page:registration": "registered homegrown foreign work permits squad list",
  "page:captaincy": "captain armband set pieces leaders",
  "page:discipline": "fines punish lateness conduct",
  tactics: "formation shape instructions lineup line-up team sheet",
  training: "sessions workload development coaching",
  "page:style": "philosophy identity style of play",
  "page:roles": "roles legends regista mezzala",
  "page:develop": "preferred moves traits lessons development",
  "page:u21": "u21 under 21 reserves league table results availability",
  "page:u18": "u18 under 18 youth league table results stats scholarships pro contracts",
  "page:youth_comps": "youth competitions cup national continental youth league caps internationals honours",
  "page:matchday": "next match team talk opponent mind games",
  competitions: "leagues cups continental supereuro world club globe cup euro crown international",
  fixtures: "results matches schedule games",
  tables: "league table standings top scorers stats",
  cups: "draw knockout europe supereuro",
  calendar: "dates diary reminders",
  "page:prep": "set pieces drills opposition training weather",
  "page:referees": "referee officials",
  "page:preseason": "friendlies camp summer",
  saved: "replays recordings watch again",
  "an:dash": "analyst ask charts data hub",
  stats: "stat finder records trivia query",
  "page:analytics": "season review monthly awards",
  transfers: "buy sell bids market",
  recruitment: "scouts scouting shortlist search players",
  "page:deals": "deadline day wanted list trials clauses",
  "page:contracts": "wages renewals release clause agents",
  "page:loans": "loaned out recall",
  club: "money budget sponsors tickets finances",
  companies: "sponsors brands kit makers suppliers sportswear partners logos",
  "page:finances": "money income spending debt tv prize",
  board: "objectives confidence chairman job security",
  staff: "coaches backroom hire",
  duties: "delegate delegation responsibilities",
  facilities: "stadium pitch training ground upgrades statue academy",
  info: "fact sheet founded colours crest kit",
  "page:clubhouse": "business supporters affiliates ownership naming rights",
  "page:vision": "long-term plan philosophy aims",
  "page:fairplay": "ffp financial fair play spending rules",
  "page:staffroom": "courses badges coaching licence",
  history: "past seasons trophies",
  news: "reports rumours headlines",
  kickfeed: "social media twitter feed posts polls",
  "page:awards": "player of the season team of the season review",
  "page:world": "glossary holidays vacation rules nations",
  "page:international": "national teams call-ups world ranking euro crown globe cup nations series qualifying caps",
  people: "knowledge secrets who knows",
  "page:speed": "fast slow simulation archive performance",
  editor: "database edit",
  devstudio: "developer numbers mods presets",
};

const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9 ]+/g, " ");

/** How well an entry matches: higher is better, 0 is no match. */
function score(e: GoToEntry, q: string): number {
  if (!q) return 1;
  const label = norm(e.label);
  const words = q.split(/\s+/).filter(Boolean);
  const extra = norm(`${e.where} ${WORDS[e.key] ?? ""}`);
  const tip = norm(e.tip);
  let total = 0;
  for (const w of words) {
    let s = 0;
    if (label.startsWith(w)) s = 100;
    else if (label.split(" ").some((x) => x.startsWith(w))) s = 70;
    else if (label.includes(w)) s = 50;
    else if (extra.split(" ").some((x) => x.startsWith(w))) s = 35;
    else if (w.length >= 3 && tip.includes(w)) s = 12;
    if (s === 0) return 0;
    total += s;
  }
  return total;
}

/**
 * Go to (Ctrl+K): type a few letters to find any screen or tool and open it
 * with Enter. With nothing typed it lists pinned and recent screens. When
 * nothing matches, Enter asks the assistant instead.
 */
export default function GoTo({
  groups,
  tools,
  recent,
  onGo,
  onAsk,
  onClose,
  allScreens,
}: {
  groups: NavGroup[];
  tools: GoToEntry[];
  recent: string[];
  onGo: (t: Tab) => void;
  onAsk: (text: string) => void;
  onClose: () => void;
  allScreens?: import("../screens/career/nav").FlatScreen[];
}) {
  const [prefs, savePrefs] = usePrefs();
  const [q, setQ] = useState("");
  const [pick, setPick] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => input.current?.focus(), []);

  const screens: GoToEntry[] = useMemo(
    () =>
      (allScreens ?? allNavScreens(groups)).map((s) => ({
        key: s.key,
        label: s.label,
        where: s.where,
        tip: s.tip,
        icon: s.icon,
        badge: s.badge,
        run: () => onGo(s.key),
      })),
    [groups, allScreens, onGo],
  );

  const shown = useMemo(() => {
    const query = norm(q).trim();
    if (!query) {
      const byKey = new Map(screens.map((s) => [s.key, s]));
      const seen = new Set<string>();
      const first = [...prefs.pins, ...recent].map((k) => byKey.get(k)).filter((s): s is GoToEntry => !!s && !seen.has(s.key) && !!seen.add(s.key));
      return [...first, ...screens.filter((s) => !seen.has(s.key)), ...tools];
    }
    return [...screens, ...tools]
      .map((e, i) => ({ e, s: score(e, query), i }))
      .filter((x) => x.s > 0)
      .sort((a, b) => b.s - a.s || a.i - b.i)
      .map((x) => x.e);
  }, [q, screens, tools, recent, prefs.pins]);

  const ask = q.trim().length > 0;
  const count = shown.length + (ask ? 1 : 0);
  useEffect(() => setPick(0), [q]);
  useEffect(() => {
    list.current?.querySelector(`[data-i="${pick}"]`)?.scrollIntoView({ block: "nearest" });
  }, [pick]);

  const run = (i: number) => {
    if (i < shown.length) {
      onClose();
      shown[i].run();
    } else if (ask) {
      onClose();
      onAsk(q.trim());
    }
  };
  const pinned = new Set(prefs.pins);
  const togglePin = (key: string) =>
    savePrefs({ ...prefs, pins: pinned.has(key) ? prefs.pins.filter((k) => k !== key) : [...prefs.pins, key].slice(-12) });

  return (
    <div className="modal-backdrop goto-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="goto" role="dialog" aria-label="Go to a screen">
        <div className="goto-input">
          <Icon name="tool:search" size={16} />
          <input
            ref={input}
            value={q}
            placeholder="Go to a screen… (try “injuries”, “contracts” or “table”)"
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setPick((p) => Math.min(count - 1, p + 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setPick((p) => Math.max(0, p - 1));
              } else if (e.key === "Enter") {
                e.preventDefault();
                run(pick);
              } else if (e.key === "Escape") {
                e.preventDefault();
                onClose();
              }
            }}
            aria-label="Screen name"
          />
          <kbd>Esc</kbd>
        </div>
        <ul className="goto-list" ref={list} role="listbox">
          {!q && shown.length > 0 && <li className="goto-hint">{prefs.pins.length || recent.length ? "Pinned and recent first" : "Every screen"}</li>}
          {shown.map((e, i) => (
            <li key={e.key} data-i={i} className={i === pick ? "on" : ""} role="option" aria-selected={i === pick} onMouseEnter={() => setPick(i)}>
              <button className="goto-go" onClick={() => run(i)}>
                <Icon name={e.icon} size={16} />
                <span className="goto-name">
                  <strong>{e.label}</strong>
                  <small>{e.where}</small>
                </span>
                <span className="goto-tip">{e.tip}</span>
                {e.badge && <span className="badge">{e.badge}</span>}
              </button>
              {!e.key.startsWith("tool:") && (
                <button
                  className={`goto-pin ${pinned.has(e.key) ? "pinned" : ""}`}
                  onClick={() => togglePin(e.key)}
                  aria-pressed={pinned.has(e.key)}
                  aria-label={pinned.has(e.key) ? `Unpin ${e.label}` : `Pin ${e.label}`}
                  data-tip={pinned.has(e.key) ? "Unpin from the top of the menu" : "Pin to the top of the menu"}
                >
                  <Icon name="tool:pin" size={13} />
                </button>
              )}
            </li>
          ))}
          {ask && (
            <li data-i={shown.length} className={`goto-ask ${pick === shown.length ? "on" : ""}`} role="option" aria-selected={pick === shown.length} onMouseEnter={() => setPick(shown.length)}>
              <button className="goto-go" onClick={() => run(shown.length)}>
                <Icon name="tool:ai" size={16} />
                <span className="goto-name">
                  <strong>Ask the assistant</strong>
                  <small>“{q.trim()}”</small>
                </span>
                <span className="goto-tip">{shown.length ? "Or let the assistant find it or do it for you" : "No screen has that name: the assistant can find it, or do it for you"}</span>
              </button>
            </li>
          )}
        </ul>
        <div className="goto-foot small muted">
          <span>
            <kbd>↑</kbd> <kbd>↓</kbd> choose · <kbd>Enter</kbd> open · pin a screen to keep it at the top of the menu
          </span>
          <button className="link small" onClick={() => savePrefs({ ...prefs, menu: prefs.menu === "full" ? "simple" : "full" })}>
            {prefs.menu === "full" ? "Switch to the Simple menu" : "Switch to the Full menu"}
          </button>
        </div>
      </div>
    </div>
  );
}
