import { useMemo, useState, type ReactNode } from "react";
import { niceDate } from "../api";
import { RichText, useNameIndex, whoByName } from "../comms/names";
import { formatInboxWhen } from "../screens/career/inboxHelpers";
import EuroBadge from "../ui/EuroBadge";
import { useGameNav } from "../ui/GameNav";
import { buildEmailDocument } from "./emailParser";
import { extractScoutReportPlayerName } from "./inboxOptimistic";
import type {
  EmailBlock,
  EmailDataTableBlock,
  EmailDealSummaryBlock,
  EmailFixtureStripBlock,
  EmailHeroBlock,
  EmailInlineAction,
  EmailMasthead,
  EmailMastheadArchetype,
  EmailRosterGridBlock,
  InboxItem,
} from "./types";
import "./emailCards.css";

const KIND_TEXT: Record<InboxItem["kind"], string> = {
  message: "Message",
  decision: "Decision Required",
  deadline: "Deadline",
};

/** Clean geometric department/sender emblem matching V4's dark broadcast style. */
function MastheadEmblem({ masthead, size = 38 }: { masthead: EmailMasthead; size?: number }) {
  if (masthead.euroLevel) {
    return (
      <div className="ec-emblem ec-emblem-euro" style={{ width: size, height: size }}>
        <EuroBadge level={masthead.euroLevel} size={size - 2} />
      </div>
    );
  }

  const icon = (arch: EmailMastheadArchetype) => {
    switch (arch) {
      case "board":
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <path d="M12 3l8 4v5c0 5-3.5 8-8 9-4.5-1-8-4-8-9V7l8-4z" />
            <path d="M9 12l2 2 4-4" />
          </svg>
        );
      case "competition":
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <path d="M7 4h10v5a5 5 0 01-10 0V4z" />
            <path d="M7 6H4v2a3 3 0 003 3M17 6h3v2a3 3 0 01-3 3M12 14v4M8 20h8" />
          </svg>
        );
      case "medical":
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
            <path d="M12 5v14M5 12h14" />
          </svg>
        );
      case "transfers":
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <path d="M4 9h14l-3-3M20 15H6l3 3" />
          </svg>
        );
      case "scouting":
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <circle cx="11" cy="11" r="6" />
            <path d="M20 20l-4.2-4.2" />
          </svg>
        );
      case "money":
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <path d="M12 3v18M16 7.5c0-1.7-1.8-3-4-3s-4 1.3-4 3 1.5 2.5 4 3 4 1.3 4 3-1.8 3-4 3-4-1.3-4-3" />
          </svg>
        );
      case "media":
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <path d="M4 11v2a4 4 0 004 4h1l5 3V4L9 7H8a4 4 0 00-4 4z" />
            <path d="M18 9a4 4 0 010 6" />
          </svg>
        );
      case "diary":
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <rect x="4" y="5" width="16" height="15" rx="2" />
            <path d="M8 3v4M16 3v4M4 10h16" />
          </svg>
        );
      default:
        return (
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <circle cx="12" cy="8" r="3.5" />
            <path d="M5 19a7 7 0 0114 0" />
          </svg>
        );
    }
  };

  return (
    <div
      className={`ec-emblem ec-tone-${masthead.tone}`}
      style={{ width: size, height: size }}
      aria-hidden="true"
    >
      {icon(masthead.archetype)}
    </div>
  );
}

function HeroBlockView({ block, compact }: { block: EmailHeroBlock; compact: boolean }) {
  return (
    <section className={`ec-hero ec-hero-${block.tone} ${compact ? "is-compact" : ""}`}>
      {block.euroLevel && (
        <div className="ec-hero-badge">
          <EuroBadge level={block.euroLevel} size={compact ? 38 : 52} />
        </div>
      )}
      <div className="ec-hero-copy">
        <div className="ec-kicker">{block.kicker}</div>
        <h3 className="ec-hero-title">
          <RichText text={block.title} />
        </h3>
        {block.subtitle && (
          <p className="ec-hero-sub">
            <RichText text={block.subtitle} />
          </p>
        )}
      </div>
    </section>
  );
}

function DataTableBlockView({ block, compact }: { block: EmailDataTableBlock; compact: boolean }) {
  const [sortKey, setSortKey] = useState<string>(block.defaultSortKey ?? block.columns[0]?.key ?? "");
  const [sortDir, setSortDir] = useState<"asc" | "desc">(block.defaultSortDir ?? "desc");
  const [expanded, setExpanded] = useState(false);

  const sortedRows = useMemo(() => {
    if (!sortKey) return block.rows;
    const copy = [...block.rows];
    const dir = sortDir === "asc" ? 1 : -1;
    copy.sort((a, b) => {
      const av = a.sortValues?.[sortKey] ?? a.cells[sortKey] ?? "";
      const bv = b.sortValues?.[sortKey] ?? b.cells[sortKey] ?? "";
      if (typeof av === "number" && typeof bv === "number") {
        return (av - bv) * dir;
      }
      return String(av).localeCompare(String(bv), undefined, { numeric: true }) * dir;
    });
    return copy;
  }, [block.rows, sortKey, sortDir]);

  const limit = compact ? Math.min(4, block.initialVisible ?? 4) : (block.initialVisible ?? sortedRows.length);
  const visibleRows = expanded ? sortedRows : sortedRows.slice(0, limit);
  const hiddenCount = Math.max(0, sortedRows.length - visibleRows.length);

  function toggleSort(colKey: string) {
    if (sortKey === colKey) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortKey(colKey);
      setSortDir("desc");
    }
  }

  return (
    <section className="ec-section ec-table-section">
      {block.title && (
        <div className="ec-section-head">
          <h4 className="ec-section-title">{block.title}</h4>
          <span className="ec-section-count">{block.rows.length} entries</span>
        </div>
      )}
      <div className="ec-table-wrap">
        <table className="ec-table">
          <thead>
            <tr>
              {block.columns.map((col) => {
                const isSorted = sortKey === col.key;
                return (
                  <th
                    key={col.key}
                    className={`${col.align === "right" ? "is-right" : col.align === "center" ? "is-center" : ""} ${isSorted ? "is-sorted" : ""}`}
                    aria-sort={isSorted ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                  >
                    <button
                      type="button"
                      className="ec-th-btn"
                      onClick={() => toggleSort(col.key)}
                    >
                      <span>{col.label}</span>
                      {isSorted && <span className="ec-sort-arrow" aria-hidden="true">{sortDir === "asc" ? "▲" : "▼"}</span>}
                    </button>
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody>
            {visibleRows.map((row) => (
              <tr key={row.id}>
                {block.columns.map((col) => {
                  const val = row.cells[col.key] ?? "";
                  const isStatusCell = row.statusColumn === col.key && row.statusTone;
                  return (
                    <td
                      key={col.key}
                      className={[
                        col.align === "right" ? "is-right" : col.align === "center" ? "is-center" : "",
                        col.numeric ? "is-num" : "",
                        isStatusCell ? `ec-text-${row.statusTone}` : "",
                      ]
                        .filter(Boolean)
                        .join(" ")}
                    >
                      {col.richText ? <RichText text={val} /> : val}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {sortedRows.length > limit && (
        <div className="ec-table-footer">
          <button
            type="button"
            className="ec-expand-btn"
            aria-expanded={expanded}
            onClick={() => setExpanded((v) => !v)}
          >
            {expanded
              ? `Show fewer (top ${limit})`
              : block.overflowSummary
                ? `Show all ${sortedRows.length} · ${block.overflowSummary}`
                : `Show all ${sortedRows.length} (+${hiddenCount} more)`}
          </button>
        </div>
      )}
    </section>
  );
}

function FixtureStripBlockView({ block, compact }: { block: EmailFixtureStripBlock; compact: boolean }) {
  const shown = compact ? block.fixtures.slice(0, 4) : block.fixtures;
  return (
    <section className="ec-section">
      {block.title && (
        <div className="ec-section-head">
          <h4 className="ec-section-title">{block.title}</h4>
          <span className="ec-section-count">{block.fixtures.length} matches</span>
        </div>
      )}
      <div className={`ec-fixture-grid ${compact ? "is-compact" : ""}`}>
        {shown.map((fx, idx) => (
          <div key={`${fx.isoDate}-${idx}`} className="ec-fixture-card">
            <div className="ec-fixture-top">
              <span className="ec-fixture-date">{fx.dateLabel}</span>
              <span className={`ec-fixture-venue ${fx.venue === "Home" ? "is-home" : "is-away"}`}>
                {fx.venue}
              </span>
            </div>
            <div className="ec-fixture-opp">
              <RichText text={fx.opponent} />
            </div>
            {fx.gapLabel && <div className="ec-fixture-gap">{fx.gapLabel}</div>}
          </div>
        ))}
      </div>
    </section>
  );
}

function RosterGridBlockView({ block, compact }: { block: EmailRosterGridBlock; compact: boolean }) {
  const grouped = useMemo(() => {
    if (!block.groupByDepartment) {
      return [["", block.people] as const];
    }
    const map = new Map<string, typeof block.people>();
    for (const p of block.people) {
      const list = map.get(p.department) ?? [];
      list.push(p);
      map.set(p.department, list);
    }
    return Array.from(map.entries());
  }, [block.people, block.groupByDepartment]);

  const groupsToShow = compact ? grouped.slice(0, 2) : grouped;

  return (
    <section className="ec-section">
      {block.title && (
        <div className="ec-section-head">
          <h4 className="ec-section-title">{block.title}</h4>
          <span className="ec-section-count">{block.people.length} personnel</span>
        </div>
      )}
      <div className="ec-roster-groups">
        {groupsToShow.map(([dept, people]) => (
          <div key={dept || "all"} className="ec-roster-group">
            {dept && <div className="ec-dept-label">{dept}</div>}
            <div className={`ec-roster-grid ${compact ? "is-compact" : ""}`}>
              {(compact ? people.slice(0, 4) : people).map((p, idx) => (
                <div key={`${p.name}-${idx}`} className="ec-person-row">
                  <div className="ec-person-main">
                    <span className="ec-person-name">
                      <RichText text={p.name} />
                    </span>
                    <span className="ec-person-role">{p.role}</span>
                  </div>
                  {p.meta && <span className="ec-person-meta">{p.meta}</span>}
                </div>
              ))}
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}

function DealSummaryBlockView({ block }: { block: EmailDealSummaryBlock }) {
  return (
    <section className={`ec-deal ec-deal-${block.dealKind}`}>
      <div className="ec-deal-head">
        <div className="ec-deal-ident">
          <div className="ec-kicker">{block.headline}</div>
          <h3 className="ec-deal-subject">
            <RichText text={block.subjectEntity} />
          </h3>
        </div>
        <div className="ec-deal-figure">
          <span className="ec-deal-figure-label">{block.primaryMetricLabel}</span>
          <strong className="ec-deal-figure-val">{block.primaryMetricValue}</strong>
        </div>
      </div>

      {block.secondaryMetrics && block.secondaryMetrics.length > 0 && (
        <div className="ec-deal-stats">
          {block.secondaryMetrics.map((m, i) => (
            <div key={i} className="ec-deal-stat">
              <span className="ec-deal-stat-label">{m.label}</span>
              <span className={`ec-deal-stat-val ${m.tone ? `ec-text-${m.tone}` : ""}`}>
                <RichText text={m.value} />
              </span>
            </div>
          ))}
        </div>
      )}

      {block.note && (
        <p className="ec-deal-note">
          <RichText text={block.note} />
        </p>
      )}
    </section>
  );
}

function renderBlock(block: EmailBlock, idx: number, compact: boolean): ReactNode {
  switch (block.type) {
    case "hero":
      return <HeroBlockView key={idx} block={block} compact={compact} />;
    case "kpi_strip": {
      const items = compact ? block.items.slice(0, 3) : block.items;
      return (
        <div key={idx} className={`ec-kpi-strip cols-${Math.min(4, items.length)}`}>
          {items.map((kpi, i) => (
            <div key={i} className="ec-kpi">
              <span className="ec-kpi-label">{kpi.label}</span>
              <strong className={`ec-kpi-val ${kpi.tone ? `ec-text-${kpi.tone}` : ""}`}>{kpi.value}</strong>
              {kpi.sub && <span className="ec-kpi-sub">{kpi.sub}</span>}
            </div>
          ))}
        </div>
      );
    }
    case "data_table":
      return <DataTableBlockView key={idx} block={block} compact={compact} />;
    case "fixture_strip":
      return <FixtureStripBlockView key={idx} block={block} compact={compact} />;
    case "roster_grid":
      return <RosterGridBlockView key={idx} block={block} compact={compact} />;
    case "deal_summary":
      return <DealSummaryBlockView key={idx} block={block} />;
    case "checklist": {
      const items = compact ? block.items.slice(0, 4) : block.items;
      return (
        <section key={idx} className="ec-section">
          {block.title && (
            <div className="ec-section-head">
              <h4 className="ec-section-title">{block.title}</h4>
            </div>
          )}
          <ul className="ec-checklist">
            {items.map((it, i) => (
              <li key={i} className="ec-checklist-item">
                <span className="ec-checklist-text">
                  <RichText text={it.text} />
                </span>
                {it.priority && (
                  <span className={`ec-checklist-priority ${it.tone ? `ec-text-${it.tone}` : ""}`}>
                    {it.priority}
                  </span>
                )}
              </li>
            ))}
          </ul>
        </section>
      );
    }
    case "progression_bar":
      return (
        <section key={idx} className="ec-section">
          {block.title && (
            <div className="ec-section-head">
              <h4 className="ec-section-title">{block.title}</h4>
            </div>
          )}
          <div className="ec-progression">
            {block.zones.map((z, i) => (
              <div
                key={i}
                className={`ec-prog-zone ec-prog-${z.tone}`}
                style={{ flexGrow: z.flex }}
              >
                <span className="ec-prog-range">{z.range}</span>
                <span className="ec-prog-outcome">{z.outcome}</span>
              </div>
            ))}
          </div>
        </section>
      );
    case "callout":
      return (
        <div key={idx} className={`ec-callout ec-callout-${block.tone}`}>
          {block.title && <strong className="ec-callout-title">{block.title}</strong>}
          <p className="ec-callout-text">
            <RichText text={block.text} />
          </p>
        </div>
      );
    case "prose":
      return (
        <div key={idx} className="ec-prose">
          {block.paragraphs.map((p, i) => (
            <p key={i}>
              <RichText text={p} />
            </p>
          ))}
        </div>
      );
  }
}

export interface EmailCardViewProps {
  item: InboxItem;
  compact?: boolean;
  canOpenScreen?: boolean;
  onOpenScreen?: (screen: string) => void;
  onInlineAction?: (action: EmailInlineAction, item: InboxItem) => void | Promise<void>;
  busyActionId?: string | null;
  actionFeedback?: { tone: "ok" | "error"; text: string } | null;
  /** Optional header utility controls (Flag / Archive / Mark unread) placed cleanly top-right. */
  utilityActions?: ReactNode;
  /** Optional extra footer controls (e.g. "Open in Inbox" inside PortalV4). */
  extraFooterActions?: ReactNode;
}

/**
 * Composable FM-inspired broadcast email card renderer.
 * Shared across the full InboxPanel and the compact PortalV4 reader.
 */
export default function EmailCardView({
  item,
  compact = false,
  canOpenScreen = false,
  onOpenScreen,
  onInlineAction,
  busyActionId = null,
  actionFeedback = null,
  utilityActions,
  extraFooterActions,
}: EmailCardViewProps) {
  const doc = useMemo(() => buildEmailDocument(item), [item]);
  const nav = useGameNav();
  const nameIndex = useNameIndex();
  const scoutPlayerName = useMemo(() => extractScoutReportPlayerName(item), [item]);
  const scoutPlayerId = useMemo(() => {
    if (item.player_id != null && item.player_id > 0) return item.player_id;
    if (!scoutPlayerName) return null;
    const hit = whoByName(nameIndex, scoutPlayerName);
    return hit && hit.kind === "player" ? hit.id : null;
  }, [item.player_id, scoutPlayerName, nameIndex]);
  const hasQuickReportLink = scoutPlayerId !== null && !!(nav?.openScoutReport || nav?.openPlayer);
  const leadsWithFocalCard = doc.blocks[0]?.type === "hero" || doc.blocks[0]?.type === "deal_summary";
  const whenText = formatInboxWhen(item, niceDate, !compact);

  // In compact Portal preview, show the most informative 2 blocks so the pane stays crisp.
  const renderedBlocks = compact ? doc.blocks.slice(0, 2) : doc.blocks;

  return (
    <div
      className={`ec-card ec-card-${doc.masthead.tone} ${compact ? "is-compact" : ""}`}
      data-template={doc.templateId}
    >
      {/* 1. Sender Masthead + Top-right Utility Strip */}
      <header className="ec-masthead">
        <div className="ec-masthead-left">
          <MastheadEmblem masthead={doc.masthead} size={compact ? 32 : 40} />
          <div className="ec-masthead-info">
            <div className="ec-sender-line">
              <strong className="ec-sender-name">
                <RichText text={doc.masthead.senderName} />
              </strong>
              <span className="ec-sep" aria-hidden="true">·</span>
              <span className="ec-sender-role">{doc.masthead.senderRole}</span>
            </div>
            <div className="ec-meta-line">
              <span className={item.kind === "decision" ? "ec-text-accent" : ""}>{KIND_TEXT[item.kind]}</span>
              <span className="ec-sep" aria-hidden="true">·</span>
              <span className="ec-meta-date">{whenText}</span>
              {item.due && item.urgent && (
                <>
                  <span className="ec-sep" aria-hidden="true">·</span>
                  <span className="ec-text-danger">Urgent</span>
                </>
              )}
            </div>
          </div>
        </div>
        {utilityActions && <div className="ec-utility-bar">{utilityActions}</div>}
      </header>

      {/* 2 & 3. Scrollable Subject + Composable Block Stack */}
      <div className="ec-scroll-body">
        {!leadsWithFocalCard && (
          <h2 className="ec-subject">
            <RichText text={doc.subject} />
          </h2>
        )}

        <div className="ec-blocks">
          {renderedBlocks.map((block, idx) => renderBlock(block, idx, compact))}
        </div>
      </div>

      {/* 4. Phase 3 Inline Feedback Banner */}
      {actionFeedback && (
        <div
          role="status"
          className={`ec-feedback ${actionFeedback.tone === "error" ? "is-error" : "is-ok"}`}
        >
          {actionFeedback.text}
        </div>
      )}

      {/* 5. Contextual Footer Actions (Phase 3 Inline Decisions + Quick Report Link + Screen Jump) */}
      {(doc.inlineActions.length > 0 || hasQuickReportLink || (canOpenScreen && item.screen) || extraFooterActions || item.kind !== "message") && (
        <footer className="ec-footer">
          <div className="ec-footer-actions">
            {doc.inlineActions.map((act) => {
              const isBusy = busyActionId === act.id;
              const btnClass =
                act.intent === "primary"
                  ? "ec-btn-primary"
                  : act.intent === "danger"
                    ? "ec-btn-danger"
                    : "secondary";
              return (
                <button
                  key={act.id}
                  type="button"
                  className={`ec-action-btn ${btnClass} ${compact ? "small" : ""}`}
                  disabled={busyActionId !== null}
                  onClick={() => onInlineAction?.(act, item)}
                  data-tip={act.tip}
                >
                  {isBusy ? "Working…" : act.label}
                </button>
              );
            })}

            {scoutPlayerId !== null && nav?.openScoutReport && (
              <button
                type="button"
                className={`ec-action-btn ${doc.inlineActions.some((a) => a.intent === "primary") ? "secondary" : "ec-btn-primary"} ${compact ? "small" : ""}`}
                onClick={() => nav.openScoutReport!(scoutPlayerId)}
                data-tip="Open the full scouting report right here"
              >
                View Scout Report
              </button>
            )}

            {scoutPlayerId !== null && nav?.openPlayer && (
              <button
                type="button"
                className={`ec-action-btn ${!nav.openScoutReport && !doc.inlineActions.some((a) => a.intent === "primary") ? "ec-btn-primary" : "secondary"} ${compact ? "small" : ""}`}
                onClick={() => nav.openPlayer(scoutPlayerId)}
                data-tip="Open the player profile"
              >
                Player Profile
              </button>
            )}

            {canOpenScreen && item.screen && onOpenScreen && (
              <button
                type="button"
                className={`ec-action-btn ${hasQuickReportLink || doc.inlineActions.some((a) => a.intent === "primary") ? "secondary" : "ec-btn-primary"} ${compact ? "small" : ""}`}
                onClick={() => onOpenScreen(item.screen!)}
                data-tip="Enter"
              >
                {doc.primaryCtaLabel}
              </button>
            )}

            {extraFooterActions}
          </div>

          {!compact && item.kind !== "message" && (
            <p className="ec-footer-hint">
              {item.kind === "decision"
                ? "Resolves automatically once answered."
                : "Clears automatically once the scheduled date passes."}
            </p>
          )}
        </footer>
      )}
    </div>
  );
}
