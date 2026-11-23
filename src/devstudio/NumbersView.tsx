import { Fragment, ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { change, fmt, pct } from "./api";
import StudioIcon from "./icons";
import NumberEditor from "./NumberEditor";
import { useGrow } from "../ui/useGrow";
import type { Group, Knob, Studio } from "./types";

type Filter = "all" | "changed" | "match" | "real" | "whole";
type Sort = "catalogue" | "name" | "change" | "group";

const FILTERS: [Filter, string, string][] = [
  ["all", "All", "Every number"],
  ["changed", "Changed", "Only numbers that differ from the game's defaults"],
  ["match", "Match results", "Numbers that reach the match engine (goals, cards, results)"],
  ["real", "Decimals", "Rates, shares, multipliers"],
  ["whole", "Whole numbers", "Counts, days, thresholds, money"],
];

/** Highlights the words of a search in a piece of text. */
function Hl({ text, words }: { text: string; words: string[] }): ReactNode {
  if (!words.length || !text) return text;
  const re = new RegExp(`(${words.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`, "ig");
  const parts = text.split(re);
  return parts.map((p, i) => (i % 2 ? <mark key={i}>{p}</mark> : <Fragment key={i}>{p}</Fragment>));
}

function ChangePill({ k }: { k: Knob }) {
  if (!k.changed) return <span className="ds-pill quiet">default</span>;
  const p = change(k.value, k.default);
  const up = k.value > k.default;
  return <span className={`ds-pill ${up ? "up" : "down"}`}>{pct(p)}</span>;
}

export default function NumbersView({
  studio,
  onSet,
  onReset,
}: {
  studio: Studio;
  onSet: (key: string, v: number) => Promise<void>;
  onReset: (keys?: string[]) => Promise<void>;
}) {
  const [group, setGroup] = useState<string>("all");
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<Sort>("catalogue");
  const [selected, setSelected] = useState<string | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);

  // "/" or Ctrl+F jumps to the search box.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement)?.tagName === "INPUT" || (e.target as HTMLElement)?.tagName === "TEXTAREA";
      if ((e.key === "/" && !typing) || (e.key === "f" && (e.ctrlKey || e.metaKey))) {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  const groups = useMemo(() => new Map(studio.groups.map((g) => [g.id, g])), [studio.groups]);
  const words = useMemo(() => query.trim().toLowerCase().split(/\s+/).filter(Boolean), [query]);

  const shown = useMemo(() => {
    let list = studio.knobs.filter((k) => {
      if (group === "changed" ? !k.changed : group !== "all" && k.group !== group) return false;
      if (filter === "changed" && !k.changed) return false;
      if (filter === "match" && !k.affects_match) return false;
      if (filter === "real" && k.num !== "real") return false;
      if (filter === "whole" && k.num !== "whole") return false;
      if (words.length) {
        const hay = `${k.label} ${k.code} ${k.key} ${k.doc} ${k.section} ${groups.get(k.group)?.label ?? ""}`.toLowerCase();
        if (!words.every((w) => hay.includes(w))) return false;
      }
      return true;
    });
    if (sort === "name") list = [...list].sort((a, b) => a.label.localeCompare(b.label));
    if (sort === "group") list = [...list].sort((a, b) => (groups.get(a.group)?.label ?? "").localeCompare(groups.get(b.group)?.label ?? "") || a.section.localeCompare(b.section));
    if (sort === "change")
      list = [...list].sort((a, b) => Math.abs(change(b.value, b.default) ?? 1e9) - Math.abs(change(a.value, a.default) ?? 1e9) || a.label.localeCompare(b.label));
    return list;
  }, [studio.knobs, group, filter, words, sort, groups]);
  // Hundreds of numbers: draw the rows near the screen, more as it scrolls.
  const [drawn, more] = useGrow(shown, { reset: `${group}|${filter}|${query}|${sort}` });

  // Section headings only make sense in catalogue order.
  const sectioned = sort === "catalogue" || sort === "group";
  const sel = studio.knobs.find((k) => k.key === selected) ?? null;
  const g: Group | undefined = groups.get(group);
  const changedHere = shown.filter((k) => k.changed).map((k) => k.key);

  return (
    <div className="ds-numbers">
      <aside className="ds-rail" aria-label="Categories">
        <div className="ds-search">
          <StudioIcon name="search" size={15} />
          <input
            ref={searchRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search every number"
            aria-label="Search numbers"
            onKeyDown={(e) => e.key === "Escape" && setQuery("")}
          />
          {query && (
            <button className="link small" onClick={() => setQuery("")} aria-label="Clear search">
              ×
            </button>
          )}
        </div>
        <nav className="ds-groups">
          <button className={`ds-group ${group === "all" ? "active" : ""}`} onClick={() => setGroup("all")}>
            <StudioIcon name="all" />
            <span>All numbers</span>
            <small>{studio.total}</small>
          </button>
          <button className={`ds-group ${group === "changed" ? "active" : ""}`} onClick={() => setGroup("changed")} disabled={!studio.changed && group !== "changed"}>
            <StudioIcon name="changed" />
            <span>Changed</span>
            <small className={studio.changed ? "hot" : ""}>{studio.changed}</small>
          </button>
          <div className="ds-rail-head">Categories</div>
          {studio.groups.map((x) => (
            <button key={x.id} className={`ds-group ${group === x.id ? "active" : ""}`} onClick={() => setGroup(x.id)} data-tip={x.blurb}>
              <StudioIcon name={x.icon} />
              <span>{x.label}</span>
              {x.changed > 0 && <i className="ds-dot" aria-label={`${x.changed} changed`} />}
              <small>{x.count}</small>
            </button>
          ))}
        </nav>
      </aside>

      <section className="ds-list">
        <div className="ds-list-head">
          <div>
            <h2 className="keep">{group === "all" ? "All numbers" : group === "changed" ? "Changed numbers" : g?.label}</h2>
            <p className="muted small">
              {group === "all" ? "Every number the game plays by. Pick a category or search." : group === "changed" ? "Everything that differs from the game's defaults." : g?.blurb}
              {g?.affects_match && <span className="ds-tag match"> Reaches match results</span>}
            </p>
          </div>
          {changedHere.length > 0 && (
            <button className="secondary small" onClick={() => onReset(changedHere)} data-tip="Put the changed numbers shown here back to the defaults">
              <StudioIcon name="reset" size={13} /> Reset {changedHere.length} shown
            </button>
          )}
        </div>
        <div className="ds-toolbar">
          <div className="ds-segment" role="group" aria-label="Filter">
            {FILTERS.map(([id, label, tip]) => (
              <button key={id} className={filter === id ? "active" : ""} onClick={() => setFilter(id)} data-tip={tip}>
                {label}
              </button>
            ))}
          </div>
          <label className="ds-sort">
            <span className="muted small">Sort</span>
            <select value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
              <option value="catalogue">By system</option>
              <option value="group">By category name</option>
              <option value="name">Name A to Z</option>
              <option value="change">Biggest change first</option>
            </select>
          </label>
          <span className="muted small ds-count">
            {shown.length === studio.knobs.length ? `${shown.length} numbers` : `${shown.length} of ${studio.knobs.length}`}
          </span>
        </div>

        {shown.length === 0 ? (
          <div className="ds-empty">
            <p>No numbers match{query ? ` "${query}"` : ""}.</p>
            <p className="muted small">Try fewer words, another category, or the All filter.</p>
          </div>
        ) : (
          <div className="ds-table" role="table">
            <div className="ds-row head" role="row">
              <span>Number</span>
              <span>Value</span>
              <span className="num">Default</span>
              <span className="num">Change</span>
              <span />
            </div>
            {drawn.map((k, i) => {
              const prev = drawn[i - 1];
              const heading = sectioned && (!prev || prev.section !== k.section || prev.group !== k.group);
              return (
                <Fragment key={k.key}>
                  {heading && (
                    <div className="ds-section" role="row">
                      {group === "all" || group === "changed" ? <span className="muted">{groups.get(k.group)?.label} · </span> : null}
                      {k.section}
                    </div>
                  )}
                  <div className={`ds-row ${selected === k.key ? "selected" : ""} ${k.changed ? "is-changed" : ""}`} role="row" onClick={() => setSelected(selected === k.key ? null : k.key)}>
                    <span className="ds-name">
                      <strong>
                        <Hl text={k.label} words={words} />
                      </strong>
                      {k.affects_match && <StudioIcon name="match" size={12} />}
                      {k.doc && (
                        <small className="muted">
                          <Hl text={k.doc} words={words} />
                        </small>
                      )}
                    </span>
                    <NumberEditor knob={k} onSet={(v) => onSet(k.key, v)} compact />
                    <span className="num muted">{fmt(k.default, k.num)}</span>
                    <span className="num">
                      <ChangePill k={k} />
                    </span>
                    <span>
                      {k.changed && (
                        <button
                          className="ds-iconbtn"
                          onClick={(e) => {
                            e.stopPropagation();
                            void onReset([k.key]);
                          }}
                          data-tip="Back to the default"
                          aria-label={`Reset ${k.label}`}
                        >
                          <StudioIcon name="reset" size={14} />
                        </button>
                      )}
                    </span>
                  </div>
                  {selected === k.key && sel && (
                    <div className="ds-inline-detail">
                      <KnobDetail k={sel} group={groups.get(sel.group)} onSet={(v) => onSet(sel.key, v)} onReset={() => onReset([sel.key])} siblings={[]} onPick={setSelected} />
                    </div>
                  )}
                </Fragment>
              );
            })}
            {more}
          </div>
        )}
      </section>

      <aside className="ds-detail" aria-label="Details">
        {sel ? (
          <KnobDetail k={sel} group={groups.get(sel.group)} onSet={(v) => onSet(sel.key, v)} onReset={() => onReset([sel.key])} siblings={studio.knobs.filter((x) => x.section === sel.section && x.group === sel.group && x.key !== sel.key)} onPick={setSelected} />
        ) : (
          <div className="ds-detail-empty">
            <StudioIcon name="studio" size={28} />
            <p>Pick a number to see what it does, where the game uses it and its range.</p>
            <ul className="muted small">
              <li>Changes apply at once, the next time the game uses the number.</li>
              <li>The tick on each slider marks the default.</li>
              <li>
                Press <kbd>/</kbd> to search. Arrow keys nudge a value (Shift for ten steps).
              </li>
              <li>Numbers marked with ⚡ reach match results.</li>
            </ul>
          </div>
        )}
      </aside>
    </div>
  );
}

function KnobDetail({ k, group, onSet, onReset, siblings, onPick }: { k: Knob; group?: Group; onSet: (v: number) => Promise<void>; onReset: () => void; siblings: Knob[]; onPick: (key: string) => void }) {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    void navigator.clipboard?.writeText(k.key);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1200);
  };
  return (
    <div className="ds-detail-body">
      <div className="ds-crumb muted small">
        {group?.label} · {k.section}
      </div>
      <h3 className="ds-detail-title">{k.label}</h3>
      <div className="ds-tags">
        {k.affects_match && <span className="ds-tag match">Reaches match results</span>}
        <span className="ds-tag">{k.num === "whole" ? "Whole number" : "Decimal"}</span>
        {k.changed ? <span className="ds-tag changed">Changed</span> : <span className="ds-tag">Default</span>}
      </div>
      <p className="ds-doc">{k.doc || "No description in the code yet. The name and where it is used say what it is for."}</p>
      <NumberEditor knob={k} onSet={onSet} />
      <dl className="ds-facts">
        <dt>Now</dt>
        <dd className="num">{fmt(k.value, k.num)}</dd>
        <dt>Default</dt>
        <dd className="num">{fmt(k.default, k.num)}</dd>
        <dt>Change</dt>
        <dd className="num">{pct(change(k.value, k.default))}</dd>
        <dt>Range</dt>
        <dd className="num">
          {fmt(k.min, k.num)} to {fmt(k.max, k.num)}
        </dd>
        <dt>Key</dt>
        <dd>
          <button className="ds-key" onClick={copy} data-tip="Copy the key (used in preset files)">
            <code>{k.key}</code> <StudioIcon name="copy" size={12} /> {copied && <span className="small muted">copied</span>}
          </button>
        </dd>
        <dt>In the code</dt>
        <dd>
          <code>{k.code}</code>
          <div className="muted small">{k.source}</div>
        </dd>
      </dl>
      <div className="row">
        <button className="secondary small" disabled={!k.changed} onClick={onReset}>
          <StudioIcon name="reset" size={13} /> Back to default
        </button>
      </div>
      {siblings.length > 0 && (
        <>
          <div className="ds-rail-head">Also in {k.section}</div>
          <ul className="ds-siblings">
            {siblings.slice(0, 12).map((s) => (
              <li key={s.key}>
                <button className="link small" onClick={() => onPick(s.key)}>
                  {s.label}
                </button>
                <span className={`num small ${s.changed ? "ds-changed-text" : "muted"}`}>{fmt(s.value, s.num)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}
