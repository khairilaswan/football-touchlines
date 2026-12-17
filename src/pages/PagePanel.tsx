import { useCallback, useEffect, useState } from "react";
import Tabs from "../ui/Tabs";
import Modal from "../ui/Modal";
import { ClubLink, CompetitionLink, PlayerLink, useGameNav } from "../ui/GameNav";
import { EntityLink } from "../ui/EntityCard";
import { RichText } from "../comms/names";
import ChatDialog from "../screens/career/ChatDialog";
import NegotiationDialog from "../comms/NegotiationDialog";
import { commsApi } from "../comms/api";
import { talkKindFor } from "../npc/talkKind";
import type { TalkKind, Who } from "../types";
import { pagesApi } from "./api";
import type { Action, Block, Card, Cell, Page, Row } from "./types";
import "./pages.css";
import { PanelCard } from "../analytics/AnalyticsScreen";
import { NationLink, openPage, takePageArgs } from "../intl/NationLink";
import { MatchLink } from "../ui/MatchLink";
import Flag from "../intl/Flag";
import Crest from "../components/Crest";
import JobSecurityView from "./JobSecurityView";
import YouthCompsView, { type YouthCompsMode } from "./YouthCompsView";

/** The same seed for a nation's crest wherever it is drawn. */
function crestSeed(code: string): number {
  let h = 2166136261;
  for (const ch of code) h = Math.imul(h ^ ch.charCodeAt(0), 16777619) >>> 0;
  return h;
}
import "../analytics/analytics.css";

/**
 * Draws one of the core's pages: tabs of notes, facts, tables, meters and
 * buttons. `args` picks what the page shows (a player to compare, a search).
 */
export default function PagePanel({
  pageKey,
  refresh,
  onChange,
  embedded = false,
  onlyTab,
}: {
  pageKey: string;
  refresh: number;
  onChange: () => void | Promise<void>;
  embedded?: boolean;
  onlyTab?: string;
}) {
  const nav = useGameNav();
  const [page, setPage] = useState<Page | null>(null);
  const [tab, setTab] = useState<string>("");
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [pending, setPending] = useState<Action | null>(null);
  const [view, setView] = useState<Record<string, unknown>>({});
  const [busy, setBusy] = useState(false);
  /** A conversation opened from a page ("Talk now"). */
  const [chat, setChat] = useState<TalkKind | null>(null);
  /** Contract talks opened from a page ("Negotiate"). */
  const [talks, setTalks] = useState<number | null>(null);

  useEffect(() => {
    setPage(null);
    // Another screen may have opened this page to show something ("nation").
    const args = takePageArgs(pageKey);
    setView(args ?? {});
    if (args) setTab("");
    setMessage(null);
    setError(null);
  }, [pageKey]);

  // Opened again while already showing: take the new arguments.
  useEffect(() => {
    const on = (e: Event) => {
      if ((e as CustomEvent).detail?.key !== pageKey) return;
      const args = takePageArgs(pageKey);
      if (args) {
        setView(args);
        setTab("");
      }
    };
    window.addEventListener("fsw-page-args", on);
    return () => window.removeEventListener("fsw-page-args", on);
  }, [pageKey]);

  useEffect(() => {
    let live = true;
    pagesApi
      .view(pageKey, view)
      .then((p) => live && setPage(p))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [pageKey, refresh, view]);

  const run = useCallback(
    async (a: Action, values: Record<string, unknown>) => {
      const args = { ...a.args, ...values };
      // "holiday_picker" opens the interactive vacation modal (days, date, or calendar + immediate return).
      if (a.command === "holiday_picker") {
        setPending(null);
        nav?.openHoliday?.();
        return;
      }
      // "talk" opens a conversation with someone straight from the page.
      if (a.command === "talk") {
        const kind = talkKindFor(args.who as Who);
        if (kind) setChat(kind);
        setPending(null);
        return;
      }
      // "negotiate" opens (or reopens) contract talks with a player;
      // "open_negotiation" reopens talks already under way.
      if (a.command === "negotiate" || a.command === "open_negotiation") {
        setPending(null);
        setError(null);
        try {
          const id = a.command === "negotiate" ? (await commsApi.negOpen(Number(args.player), null)).view.id : Number(args.id);
          setTalks(id);
        } catch (e) {
          setError(String(e));
        }
        return;
      }
      // "go" opens another page ("page": its key, the rest what it shows).
      if (a.command === "go") {
        const { page: key, ...rest } = args as Record<string, unknown>;
        setPending(null);
        openPage(String(key), rest);
        return;
      }
      // "show" only changes what the page displays; nothing happens in the game.
      if (a.command === "show") {
        setView((v) => ({ ...v, ...args }));
        // The page puts what was asked for on its first tab.
        setTab("");
        setPending(null);
        return;
      }
      setBusy(true);
      setError(null);
      try {
        const r = await pagesApi.act(pageKey, a.command, args, view);
        setPage(r.page);
        setMessage(r.message);
        setPending(null);
        await onChange();
      } catch (e) {
        setError(String(e));
        setPending(null);
      } finally {
        setBusy(false);
      }
    },
    [pageKey, onChange, view],
  );

  const press = (a: Action) => {
    if (a.disabled) return;
    if (a.inputs.length > 0 || a.confirm) setPending(a);
    else void run(a, {});
  };

  if (!page) return <div className="panel">{error ? <p className="error">{error}</p> : <p className="muted">Loading…</p>}</div>;
  const activeKey = onlyTab ?? tab;
  const current = page.tabs.find((t) => t.key === activeKey) ?? page.tabs[0];

  return (
    <div className={`panel page-panel ${embedded ? "is-embedded" : ""}`}>
      {!embedded && (
        <header className="page-head">
          <h2 className="screen-title">{page.title}</h2>
          {page.intro && <p className="muted">{page.intro}</p>}
        </header>
      )}
      {!onlyTab && page.tabs.length > 1 && (
        <Tabs
          header={!embedded}
          variant={embedded ? "underline" : "default"}
          tabs={page.tabs.map((t) => [t.key, t.label, t.badge > 0 ? t.badge : undefined])}
          value={current?.key ?? ""}
          onChange={setTab}
        />
      )}
      {message && (
        <p className="page-message" role="status">
          {message}
          <button className="link" onClick={() => setMessage(null)} aria-label="Dismiss">
            ×
          </button>
        </p>
      )}
      {error && <p className="error">{error}</p>}
      {pageKey === "jobs" && current?.key === "watch" ? (
        <JobSecurityView
          refresh={refresh}
          busy={busy}
          onApply={async (clubId) => {
            setBusy(true);
            setError(null);
            try {
              const r = await pagesApi.act("jobs", "apply", { club: clubId }, view);
              setPage(r.page);
              setMessage(r.message);
              await onChange();
            } catch (e) {
              setError(String(e));
            } finally {
              setBusy(false);
            }
          }}
        />
      ) : pageKey === "youth_comps" && (current?.key === "mine" || current?.key === "all" || current?.key === "intl" || current?.key === "roll") ? (
        <YouthCompsView refresh={refresh} mode={current.key as YouthCompsMode} />
      ) : (
        <div className="page-blocks">{current?.blocks.map((b, i) => <BlockView key={`${current.key}-${i}`} block={b} press={press} busy={busy} />)}</div>
      )}
      {chat && (
        <ChatDialog
          kind={chat}
          onClose={() => {
            setChat(null);
            setView((v) => ({ ...v }));
            void onChange();
          }}
        />
      )}
      {talks !== null && (
        <NegotiationDialog
          id={talks}
          onClose={(changed) => {
            setTalks(null);
            setView((v) => ({ ...v }));
            if (changed) void onChange();
          }}
        />
      )}
      {pending && <ActionDialog action={pending} busy={busy} onCancel={() => setPending(null)} onRun={(v) => run(pending, v)} />}
    </div>
  );
}

const DELEGATE_CHECKBOX_COMMANDS = new Set(["bteam_auto", "toggle_delegate", "toggle_team_mirror", "toggle_team_attend"]);

function ActionButton({ a, press, busy, small }: { a: Action; press: (a: Action) => void; busy: boolean; small?: boolean }) {
  if (DELEGATE_CHECKBOX_COMMANDS.has(a.command)) {
    const checked =
      typeof a.args?.checked === "boolean"
        ? a.args.checked
        : a.label.includes("✓") || a.label.toLowerCase().includes("pick them myself");
    const checkboxLabel =
      a.command === "bteam_auto"
        ? "Delegate B-team selection to staff"
        : a.label.replace(/\s*✓\s*$/, "");
    return (
      <label
        className={`yth-check ${busy || a.disabled ? "is-disabled" : ""}`}
        data-tip={a.disabled || a.tip || undefined}
      >
        <input
          type="checkbox"
          checked={checked}
          disabled={busy || !!a.disabled}
          onChange={() => press(a)}
        />
        <span>{checkboxLabel}</span>
      </label>
    );
  }
  const cls = `${a.style === "primary" ? "" : "secondary"} ${a.style === "danger" ? "danger" : ""} ${small ? "small" : ""}`;
  return (
    <button className={cls} disabled={busy || !!a.disabled} onClick={() => press(a)} data-tip={a.disabled || a.tip || undefined}>
      {a.label}
    </button>
  );
}

function CellView({ c }: { c: Cell }) {
  const body =
    c.player !== undefined ? (
      <PlayerLink id={c.player} name={c.text} />
    ) : c.club !== undefined ? (
      <ClubLink id={c.club} name={c.text} />
    ) : c.nation !== undefined ? (
      <NationLink code={c.nation} name={c.text} />
    ) : c.fixture !== undefined ? (
      <MatchLink fixture={c.fixture} played={!c.text.includes("Preview") && c.text !== "v" && c.text !== "To play"}>
        {c.text}
      </MatchLink>
    ) : c.intl_match !== undefined ? (
      <MatchLink fixture={c.intl_match} intl played={c.text !== "v"}>
        {c.text}
      </MatchLink>
    ) : c.competition !== undefined ? (
      <CompetitionLink id={c.competition} name={c.text} />
    ) : c.intl_comp !== undefined ? (
      <CompetitionLink intlKey={c.intl_comp} name={c.text} />
    ) : c.who && c.who.kind !== "user" ? (
      <EntityLink kind={c.who.kind} id={c.who.id}>
        {c.text}
      </EntityLink>
    ) : (
      <RichText text={c.text} />
    );
  return (
    <td className={c.tone ? `tone-${c.tone}` : undefined} data-tip={c.tip || undefined}>
      {body}
    </td>
  );
}

function RowView({ r, press, busy, actions }: { r: Row; press: (a: Action) => void; busy: boolean; actions: boolean }) {
  return (
    <tr className={r.tone ? `row-${r.tone}` : undefined}>
      {r.cells.map((c, i) => (
        <CellView key={i} c={c} />
      ))}
      {actions && (
        <td className="page-row-actions">
          {r.actions.map((a, i) => (
            <ActionButton key={i} a={a} press={press} busy={busy} small />
          ))}
        </td>
      )}
    </tr>
  );
}

function CardView({ c, compact }: { c: Card; compact?: boolean }) {
  if (c.nation) {
    const [a, b] = c.colours ?? ["#888888", "#ffffff"];
    return (
      <div className="page-card nation-card">
        <span className="nation-badges">
          <Flag code={c.nation} size={44} title={`Flag of ${c.value}`} />
          <Crest seed={crestSeed(c.nation)} primary={a} secondary={b} code={c.nation} size={44} title={`${c.value} football association crest`} />
        </span>
        <span>
          {c.title && <span className="page-card-title">{c.title}</span>}
          <strong className="page-card-value">{c.value}</strong>
          {c.detail && <span className="page-card-detail">{c.detail}</span>}
        </span>
      </div>
    );
  }
  const value = c.player !== undefined ? <PlayerLink id={c.player} name={c.value} /> : c.club !== undefined ? <ClubLink id={c.club} name={c.value} /> : <RichText text={c.value} />;
  return (
    <div className={`page-card ${c.tone ? `tone-${c.tone}` : ""} ${compact ? "compact" : ""}`}>
      {c.title && <span className="page-card-title">{c.title}</span>}
      <strong className="page-card-value">{value}</strong>
      {c.detail && (
        <span className="page-card-detail">
          <RichText text={c.detail} />
        </span>
      )}
    </div>
  );
}

function BlockView({ block: b, press, busy }: { block: Block; press: (a: Action) => void; busy: boolean }) {
  switch (b.kind) {
    case "chart":
      return (
        <div className="an an-embed">
          <div className="an-grid">
            <PanelCard p={{ ...b.panel, size: "xl" }} />
          </div>
        </div>
      );
    case "note":
      return (
        <p className={`page-note ${b.tone ? `tone-${b.tone}` : ""}`}>
          <RichText text={b.text} />
        </p>
      );
    case "facts":
      return (
        <section className="page-section">
          {b.title && <h3>{b.title}</h3>}
          <dl className="page-facts">
            {b.rows.map((f, i) => (
              <div key={i} data-tip={f.tip || undefined}>
                <dt>{f.label}</dt>
                <dd className={f.tone ? `tone-${f.tone}` : undefined}>
                  <RichText text={f.value} />
                </dd>
              </div>
            ))}
          </dl>
        </section>
      );
    case "table": {
      const actions = b.rows.some((r) => r.actions.length > 0);
      return (
        <section className="page-section">
          {b.title && <h3>{b.title}</h3>}
          {b.rows.length === 0 ? (
            <p className="muted">{b.empty}</p>
          ) : (
            <div className="page-table-wrap">
              <table className="page-table">
                <thead>
                  <tr>
                    {b.columns.map((c, i) => (
                      <th key={i}>{c}</th>
                    ))}
                    {actions && <th />}
                  </tr>
                </thead>
                <tbody>
                  {b.rows.map((r, i) => (
                    <RowView key={i} r={r} press={press} busy={busy} actions={actions} />
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      );
    }
    case "meter":
      return (
        <div className="page-meter">
          <div className="page-meter-head">
            <span>{b.label}</span>
            <strong className={b.tone ? `tone-${b.tone}` : undefined}>{b.text}</strong>
          </div>
          <div className="page-meter-bar" role="img" aria-label={`${b.label}: ${b.text}`}>
            <i className={`fill-${b.tone || "ok"}`} style={{ width: `${Math.max(2, Math.min(100, b.value))}%` }} />
          </div>
        </div>
      );
    case "actions":
      return (
        <section className="page-section">
          {b.title && <h3>{b.title}</h3>}
          <div className="row wrap page-actions">
            {b.actions.map((a, i) => (
              <ActionButton key={i} a={a} press={press} busy={busy} />
            ))}
          </div>
        </section>
      );
    case "question":
      return (
        <section className="page-section page-question">
          {b.title && <h3>{b.title}</h3>}
          <p className="page-question-text">
            <RichText text={b.text} />
          </p>
          <div className="page-answers">
            {b.options.map((a, i) => (
              <button key={i} className="secondary" disabled={busy || !!a.disabled} onClick={() => press(a)} data-tip={a.disabled || a.tip || undefined}>
                {a.label}
              </button>
            ))}
          </div>
        </section>
      );
    case "bars": {
      const max = Math.max(1, ...b.rows.map((r) => Math.abs(r.value)));
      return (
        <section className="page-section">
          {b.title && <h3>{b.title}</h3>}
          <div className="page-bars">
            {b.rows.map((r, i) => (
              <div key={i} className="page-bar">
                <span className="page-bar-label">{r.label}</span>
                <div className="page-bar-track" role="img" aria-label={`${r.label}: ${r.text}`}>
                  <i className={`fill-${r.tone || "ok"}`} style={{ width: `${r.value === 0 ? 0 : Math.max(1, (Math.abs(r.value) / max) * 100)}%` }} />
                </div>
                <strong className={`page-bar-text ${r.tone ? `tone-${r.tone}` : ""}`}>{r.text}</strong>
              </div>
            ))}
          </div>
        </section>
      );
    }
    case "cards":
      return (
        <section className="page-section">
          {b.title && <h3>{b.title}</h3>}
          <div className="page-cards">
            {b.cards.map((c, i) => (
              <CardView key={i} c={c} />
            ))}
          </div>
        </section>
      );
    case "lineup":
      return (
        <section className="page-section">
          {b.title && <h3>{b.title}</h3>}
          <div className="page-lineup">
            {[...b.lines].reverse().map((line, i) => (
              <div key={i} className="page-lineup-line">
                {line.map((c, j) => (
                  <CardView key={j} c={c} compact />
                ))}
              </div>
            ))}
          </div>
        </section>
      );
    case "compare":
      return (
        <section className="page-section">
          {b.title && <h3>{b.title}</h3>}
          <table className="page-table page-compare">
            <thead>
              <tr>
                <th>{b.left}</th>
                <th />
                <th>{b.right}</th>
              </tr>
            </thead>
            <tbody>
              {b.rows.map((r, i) =>
                r.heading ? (
                  <tr key={i} className="page-compare-heading">
                    <td colSpan={3}>{r.label}</td>
                  </tr>
                ) : (
                  <tr key={i}>
                    <td className={r.better < 0 ? "tone-good" : undefined}>{r.left}</td>
                    <td className="muted">{r.label}</td>
                    <td className={r.better > 0 ? "tone-good" : undefined}>{r.right}</td>
                  </tr>
                ),
              )}
            </tbody>
          </table>
        </section>
      );
  }
}

function ActionDialog({ action: a, busy, onCancel, onRun }: { action: Action; busy: boolean; onCancel: () => void; onRun: (values: Record<string, unknown>) => void }) {
  const [values, setValues] = useState<Record<string, unknown>>(() => Object.fromEntries(a.inputs.map((i) => [i.key, i.value])));
  const set = (k: string, v: unknown) => setValues((o) => ({ ...o, [k]: v }));
  return (
    <Modal
      title={a.label}
      onClose={onCancel}
      footer={
        <>
          <button className="secondary" onClick={onCancel}>
            Cancel
          </button>
          <button className={a.style === "danger" ? "danger" : ""} disabled={busy} onClick={() => onRun(values)}>
            {a.inputs.length > 0 ? a.label : "Yes"}
          </button>
        </>
      }
    >
      {a.confirm && <p>{a.confirm}</p>}
      {a.inputs.map((i) => (
        <label key={i.key} className="page-input">
          <span>{i.label}</span>
          {i.kind === "select" ? (
            <select value={String(values[i.key] ?? "")} onChange={(e) => set(i.key, e.target.value)}>
              {i.options.map(([v, l]) => (
                <option key={v} value={v}>
                  {l}
                </option>
              ))}
            </select>
          ) : i.kind === "text" ? (
            <input type="text" value={String(values[i.key] ?? "")} onChange={(e) => set(i.key, e.target.value)} />
          ) : i.kind === "date" ? (
            <input type="date" value={String(values[i.key] ?? "")} onChange={(e) => set(i.key, e.target.value)} />
          ) : (
            <input
              type="number"
              value={Number(values[i.key] ?? 0)}
              min={i.min ?? undefined}
              max={i.max ?? undefined}
              step={i.kind === "money" ? 1000 : 1}
              onChange={(e) => set(i.key, Number(e.target.value))}
            />
          )}
        </label>
      ))}
    </Modal>
  );
}
