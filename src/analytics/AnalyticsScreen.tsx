import { useEffect, useRef, useState } from "react";
import Tabs from "../ui/Tabs";
import Picker from "../statlab/Picker";
import { anApi } from "./api";
import { ChartView, toCsv } from "./charts";
import type { Analyst, Answer, Control, Panel, SectionView } from "./types";
import "../statlab/statlab.css";
import "./analytics.css";

export interface AnLink {
  section?: string;
  tab?: string;
  args?: Record<string, unknown>;
  ask?: string;
}

function download(name: string, text: string) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type: "text/csv" }));
  a.download = name.replace(/[^\w-]+/g, "_") + ".csv";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}

/** One panel: title, chart, notes, and its pin and export buttons. */
export function PanelCard({
  p,
  onPin,
  onPlayer,
  onClip,
  clip,
  extra,
}: {
  p: Panel;
  onPin?: () => Promise<unknown> | void;
  onPlayer?: (id: number) => void;
  onClip?: (i: number) => void;
  clip?: number;
  extra?: React.ReactNode;
}) {
  const [pinned, setPinned] = useState(false);
  const [pinning, setPinning] = useState(false);
  const [pinErr, setPinErr] = useState("");
  const handlePin = () => {
    if (!onPin || pinned || pinning) return;
    setPinning(true);
    setPinErr("");
    Promise.resolve(onPin())
      .then(() => setPinned(true))
      .catch((e) => setPinErr(String(e)))
      .finally(() => setPinning(false));
  };
  return (
    <section className={`an-panel size-${p.size} ${p.locked ? "locked" : ""}`}>
      <header className="an-panel-head">
        <div>
          <h3>{p.title}</h3>
          {p.sub && <p className="muted small an-sub">{p.sub}</p>}
          {pinErr && <p className="error small">{pinErr}</p>}
        </div>
        <div className="an-panel-actions">
          {extra}
          {!p.locked && onPin && (
            <button
              className="an-icon"
              disabled={pinned || pinning}
              data-tip={pinned ? "On your dashboard" : "Pin to the dashboard: it updates after every match"}
              onClick={handlePin}
            >
              {pinned ? "✓" : "📌"}
            </button>
          )}
          {!p.locked && p.chart.type !== "clips" && (
            <button className="an-icon" data-tip="Export the data as CSV" onClick={() => download(p.title, toCsv(p.chart))}>
              ⤓
            </button>
          )}
        </div>
      </header>
      {p.locked ? (
        <div className="an-locked">
          <span className="an-lock">🔒</span>
          <span className="muted small">{p.locked}</span>
        </div>
      ) : (
        <ChartView chart={p.chart} onPlayer={onPlayer} onClip={onClip} clip={clip} />
      )}
      {p.notes && p.notes.length > 0 && (
        <div className="an-notes">
          {p.notes.map((n, i) => (
            <p key={i} className="muted small">
              {n}
            </p>
          ))}
        </div>
      )}
    </section>
  );
}

export function AnalystBadge({ a }: { a: Analyst }) {
  return (
    <span className={`an-badge tier-${a.tier.toLowerCase()}`} data-tip={`${a.head ? `Head of analysis: ${a.head}. ` : "No head of performance analysis: you read the numbers yourself. "}${a.analysts} analyst${a.analysts === 1 ? "" : "s"}, level ${a.level}. ${a.next}`}>
      Analysts: {a.tier}
    </span>
  );
}

function Controls({ controls, onChange }: { controls: Control[]; onChange: (key: string, v: string | string[]) => void }) {
  if (controls.length === 0) return null;
  return (
    <div className="an-controls">
      {controls.map((c) =>
        c.kind === "multi" ? (
          <div key={c.key} className="an-multi">
            <span className="muted small">{c.label}</span>
            {c.value.map((v) => (
              <span key={v} className="an-chip">
                {c.options.find((o) => o.value === v)?.label ?? v}
                <button className="link" aria-label="Remove" onClick={() => onChange(c.key, c.value.filter((x) => x !== v))}>
                  ✕
                </button>
              </span>
            ))}
            {c.value.length < c.max && (
              <Picker
                items={c.options.filter((o) => !c.value.includes(o.value)).map((o) => ({ value: o.value, label: o.label, detail: o.detail ?? undefined }))}
                value=""
                placeholder="+ Add a player"
                onChange={(v) => onChange(c.key, [...c.value, v])}
                label={c.label}
              />
            )}
          </div>
        ) : (
          <label key={c.key} className="an-control">
            <span className="muted small">{c.label}</span>
            <Picker items={c.options.map((o) => ({ value: o.value, label: o.label, detail: o.detail ?? undefined }))} value={c.value[0] ?? ""} onChange={(v) => onChange(c.key, v)} wide label={c.label} />
          </label>
        ),
      )}
    </div>
  );
}

/** Ask the analyst: a question in plain words, answered with a chart. */
export function AskBox({ initial, onPlayer, onOpen, compact }: { initial?: string; onPlayer: (id: number) => void; onOpen: (section: string, tab: string, args: Record<string, unknown>) => void; compact?: boolean }) {
  const [text, setText] = useState(initial ?? "");
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [busy, setBusy] = useState(false);
  const [askErr, setAskErr] = useState("");
  const reqRef = useRef(0);
  const ask = (q: string) => {
    if (!q.trim()) return;
    const seq = ++reqRef.current;
    setText(q);
    setBusy(true);
    setAskErr("");
    anApi
      .ask(q)
      .then((res) => {
        if (seq !== reqRef.current) return;
        setAnswer(res);
      })
      .catch((e) => {
        if (seq !== reqRef.current) return;
        setAskErr(String(e));
      })
      .finally(() => {
        if (seq === reqRef.current) setBusy(false);
      });
  };
  useEffect(() => {
    if (initial) ask(initial);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initial]);
  useEffect(() => () => { reqRef.current += 1; }, []);
  return (
    <section className={`an-ask ${compact ? "compact" : ""}`}>
      <form
        className="an-ask-form"
        onSubmit={(e) => {
          e.preventDefault();
          ask(text);
        }}
      >
        <span className="an-ask-icon">💬</span>
        <input className="sf-search" placeholder="Ask the analyst: “How is Saka's form?”, “Do we fade late?”, “What are Arsenal's weaknesses?”" value={text} onChange={(e) => setText(e.target.value)} />
        <button type="submit" disabled={busy}>
          {busy ? "Thinking…" : "Ask"}
        </button>
      </form>
      {askErr && <p className="error small">{askErr}</p>}
      {!answer && !compact && (
        <div className="sf-chips small">
          {[
            "How did the last match go?",
            "Are we unlucky this season?",
            "Do we fade after 70 minutes?",
            "Which pairs work best together?",
            "What are the next opponent's weaknesses?",
            "Which talks work on which players?",
          ].map((s) => (
            <button key={s} onClick={() => ask(s)}>
              {s}
            </button>
          ))}
        </div>
      )}
      {answer && (
        <div className="an-answer">
          <p className="an-answer-text">{answer.text}</p>
          {answer.panels.length > 0 && (
            <div className="an-grid">
              {answer.panels.map((p) => (
                <PanelCard key={p.key} p={p} onPlayer={onPlayer} />
              ))}
            </div>
          )}
          <div className="an-answer-foot">
            {answer.open && (
              <button className="link" onClick={() => onOpen(answer.open![0], answer.open![1], (answer.open![2] as Record<string, unknown>) ?? {})}>
                Open the full analysis →
              </button>
            )}
            <button className="link muted" onClick={() => setAnswer(null)}>
              Close
            </button>
          </div>
        </div>
      )}
    </section>
  );
}

/**
 * One Analytics screen (match, player, team, opposition, club, FSW): header
 * tabs, the pickers, and a grid of panels from the core.
 */
export default function AnalyticsScreen({
  section,
  refresh,
  onPlayer,
  link,
  onOpen,
}: {
  section: string;
  refresh: number;
  onPlayer: (id: number) => void;
  link?: AnLink | null;
  onOpen: (section: string, tab: string, args: Record<string, unknown>) => void;
}) {
  const [tab, setTab] = useState(link?.tab ?? "");
  const [args, setArgs] = useState<Record<string, unknown>>(link?.args ?? {});
  const [view, setView] = useState<SectionView | null>(null);
  const [error, setError] = useState("");
  const [clip, setClip] = useState<number | undefined>(undefined);

  useEffect(() => {
    setTab(link?.tab ?? "");
    setArgs(link?.args ?? {});
  }, [section, link]);

  useEffect(() => {
    let live = true;
    anApi
      .section(section, tab, args)
      .then((v) => {
        if (!live) return;
        setView(v);
        setError("");
        if (!tab) setTab(v.tab);
      })
      .catch((e) => {
        if (!live) return;
        setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [section, tab, args, refresh]);

  if (error) return <p className="error">{error}</p>;
  if (!view) return <p className="muted">Loading…</p>;
  const change = (key: string, v: string | string[]) => setArgs({ ...view.args, ...args, [key]: v });
  const openClip = (i: number) => {
    setClip(i);
    setTab("replays");
  };
  return (
    <div className="an">
      <Tabs header value={view.tab} onChange={(t) => (setClip(undefined), setTab(t))} tabs={view.tabs.map((t) => [t.key, t.label, undefined, t.tip])} />
      <div className="an-top">
        <Controls controls={view.controls} onChange={change} />
        <AnalystBadge a={view.analyst} />
      </div>
      <div className="an-grid">
        {view.panels.map((p) => (
          <PanelCard key={`${view.tab}-${p.key}`} p={p} onPlayer={onPlayer} onClip={openClip} clip={clip} onPin={() => anApi.pin(view.section, view.tab, p.key, view.args, p.title)} />
        ))}
      </div>
      <AskBox compact onPlayer={onPlayer} onOpen={onOpen} />
    </div>
  );
}
