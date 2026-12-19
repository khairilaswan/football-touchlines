import { useEffect, useMemo, useState } from "react";
import { api, niceDate } from "../../../api";
import { kickfeedApi } from "../../../kickfeed/api";
import type { FeedView, PostView } from "../../../kickfeed/types";
import type { NewsFeed, NewsView } from "../../../officeTypes";
import { pagesApi } from "../../../pages/api";
import type { Page } from "../../../pages/types";
import type { CareerHeader } from "../../../types";
import Modal from "../../../ui/Modal";
import ChatDialog from "../ChatDialog";
import type { Tab } from "../CareerScreen";
import { OverviewHero, OverviewKpiStrip, OverviewShortcuts, type OverviewKpiItem } from "./OverviewKit";

type NewsFilter = "all" | "ours" | "transfers";

interface WhisperItem {
  title: string;
  detail: string;
  tone?: string;
}

function extractWhispers(page: Page | null): WhisperItem[] {
  if (!page) return [];
  const out: WhisperItem[] = [];
  for (const tab of page.tabs ?? []) {
    for (const b of tab.blocks ?? []) {
      if (b.kind === "cards") {
        for (const c of b.cards) {
          out.push({ title: c.title || c.value, detail: c.detail || c.value, tone: c.tone });
        }
      } else if (b.kind === "table") {
        for (const r of b.rows) {
          const texts = r.cells.map((c) => c.text).filter(Boolean);
          if (texts.length > 0) {
            out.push({ title: texts[0], detail: texts.slice(1).join(" · "), tone: r.tone });
          }
        }
      } else if (b.kind === "note" && b.text) {
        out.push({ title: tab.label || "Grapevine", detail: b.text, tone: b.tone });
      }
      if (out.length >= 6) return out;
    }
  }
  return out;
}

export default function SocialOverview({
  header,
  refresh,
  onTab,
  onChange,
}: {
  header: CareerHeader;
  refresh: number;
  onTab: (t: Tab) => void;
  onChange: () => void | Promise<void>;
}) {
  const [newsFeed, setNewsFeed] = useState<NewsFeed | null>(null);
  const [feed, setFeed] = useState<FeedView | null>(null);
  const [grapevine, setGrapevine] = useState<Page | null>(null);
  const [newsFilter, setNewsFilter] = useState<NewsFilter>("all");
  const [selectedNews, setSelectedNews] = useState<NewsView | null>(null);
  const [pressOpen, setPressOpen] = useState(false);

  useEffect(() => {
    let live = true;
    api.newsFeed().then((v) => live && setNewsFeed(v)).catch(() => live && setNewsFeed(null));
    kickfeedApi.feed("for_you").then((v) => live && setFeed(v)).catch(() => live && setFeed(null));
    pagesApi.view("grapevine").then((v) => live && setGrapevine(v)).catch(() => live && setGrapevine(null));
    return () => {
      live = false;
    };
  }, [refresh, header.club_id]);

  const filteredNews = useMemo(() => {
    const items = newsFeed?.items ?? [];
    const list = items.filter((n) => {
      if (newsFilter === "ours") return n.ours;
      if (newsFilter === "transfers") return n.category === "transfer" || n.category === "rumour";
      return true;
    });
    return [...list]
      .sort((a, b) => (b.ours ? 1 : 0) - (a.ours ? 1 : 0) || b.importance - a.importance)
      .slice(0, 6);
  }, [newsFeed, newsFilter]);

  const featuredPosts = useMemo(() => (feed?.posts ?? []).slice(0, 4), [feed]);
  const whispers = useMemo(() => extractWhispers(grapevine), [grapevine]);

  const handleVote = async (post: PostView, optionIdx: number) => {
    try {
      const done = await kickfeedApi.vote(post.id, optionIdx);
      if (done.post) {
        setFeed((prev) =>
          prev
            ? { ...prev, posts: prev.posts.map((p) => (p.id === post.id ? done.post! : p)) }
            : prev,
        );
      }
    } catch {
      /* ignore */
    }
  };

  const kpis: OverviewKpiItem[] = useMemo(() => {
    const unreadNews = header.news_unread ?? newsFeed?.unread_ours ?? 0;
    const kfUnread = feed?.unread ?? header.kickfeed_unread ?? 0;
    // fan_mood runs -100..100: shown as 0..100%, as on the Kickfeed screen.
    const fanMoodPct = feed ? Math.round((feed.fan_mood + 100) / 2) : 70;
    return [
      {
        id: "news",
        label: "Newsroom",
        value: `${unreadNews} unread`,
        sub: `${newsFeed?.open_rumours_ours ?? 0} live transfer rumours around club`,
        tone: "volt",
        targetTab: "news",
      },
      {
        id: "kickfeed",
        label: "Kickfeed",
        value: `${kfUnread} new`,
        sub: feed ? `${feed.me.handle} · ${feed.me.followers.toLocaleString()} followers` : "Football social network",
        tone: "cyan",
        targetTab: "kickfeed",
      },
      {
        id: "fan-mood",
        label: "Fan Sentiment",
        value: feed?.fan_word ?? "Steady",
        sub: `${fanMoodPct}% supporter pulse · ${feed?.trending.length ?? 0} trends`,
        tone: "gold",
        targetTab: "kickfeed",
      },
      {
        id: "grapevine-press",
        label: "Grapevine & Press",
        value: header.press_due ? "Press Due" : `${whispers.length} whispers`,
        sub: header.press_due ? "Media waiting in Press Room" : "Dressing-room chatter & media desk",
        tone: "crimson",
        onClick: () => (header.press_due ? setPressOpen(true) : onTab("page:grapevine")),
      },
    ];
  }, [header, newsFeed, feed, whispers.length, onTab]);

  return (
    <div className="v4-portal v4-overview-page">
      {pressOpen && (
        <ChatDialog
          kind={{ kind: "press", fixture: null }}
          onClose={(changed) => {
            setPressOpen(false);
            if (changed) void onChange();
          }}
        />
      )}

      {selectedNews && (
        <Modal
          title={selectedNews.headline}
          onClose={() => setSelectedNews(null)}
          size="wide"
          footer={
            <button
              type="button"
              className="secondary"
              onClick={() => {
                setSelectedNews(null);
                onTab("news");
              }}
            >
              Open Full Newsroom
            </button>
          }
        >
          <p className="muted small" style={{ marginTop: 0 }}>
            {selectedNews.source} · {niceDate(selectedNews.date)}
          </p>
          <p style={{ lineHeight: 1.6 }}>{selectedNews.body}</p>
        </Modal>
      )}

      {/* ==================== 1. SOCIAL & MEDIA HERO ==================== */}
      <OverviewHero
        ariaLabel="Social Overview"
        kicker="NEWS · KICKFEED · GRAPEVINE · PRESS ROOM"
        title="Social Overview"
        subtitle={
          feed
            ? `${feed.me.name} (${feed.me.handle}) · ${feed.me.followers.toLocaleString()} followers · Fan mood: ${feed.fan_word}`
            : `Breaking headlines, Kickfeed fan & player stream, dressing-room Grapevine and Press Room`
        }
        ribbon={header.press_due ? "PRESS CONFERENCE DUE" : `FANS: ${(feed?.fan_word ?? "TUNED IN").toUpperCase()}`}
        ribbonLive={!!header.press_due}
        actions={
          <>
            <button type="button" className="v4-cta-gloss small" onClick={() => onTab("kickfeed")}>
              Open Kickfeed
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("news")}>
              Newsroom
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("page:grapevine")}>
              Grapevine
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => setPressOpen(true)}>
              {header.press_due ? "🎙️ Enter Press Room" : "Press Room"}
            </button>
          </>
        }
      >
        <OverviewKpiStrip items={kpis} onTab={onTab} ariaLabel="Social telemetry KPIs" />
      </OverviewHero>

      {/* ==================== 2. 2-COLUMN SPLIT: NEWSROOM + KICKFEED ==================== */}
      <div className="v4-portal-split is-even">
        <section className="v4-glass-panel" aria-label="News headlines">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Newsroom Headlines</h3>
              <div className="v4-filter-pills" role="tablist" aria-label="News filter">
                <button
                  type="button"
                  className={newsFilter === "all" ? "active" : ""}
                  onClick={() => setNewsFilter("all")}
                >
                  All
                </button>
                <button
                  type="button"
                  className={newsFilter === "ours" ? "active" : ""}
                  onClick={() => setNewsFilter("ours")}
                >
                  Our Club
                </button>
                <button
                  type="button"
                  className={newsFilter === "transfers" ? "active" : ""}
                  onClick={() => setNewsFilter("transfers")}
                >
                  Transfers
                </button>
              </div>
            </div>
            <button type="button" className="link small" onClick={() => onTab("news")}>
              All News →
            </button>
          </header>

          {filteredNews.length === 0 ? (
            <p className="muted small">No stories in this news filter yet.</p>
          ) : (
            <div className="v4-mini-list">
              {filteredNews.map((n) => (
                <button
                  key={n.id}
                  type="button"
                  className="v4-mini-row"
                  onClick={() => setSelectedNews(n)}
                >
                  <div className="row spread tight" style={{ width: "100%" }}>
                    <span className="v4-mini-kicker">
                      {n.source} · {niceDate(n.date, false)}
                    </span>
                    {n.ours && <span className="v4-ov-pill tone-volt">Club</span>}
                  </div>
                  <strong>{n.headline}</strong>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="v4-glass-panel" aria-label="Kickfeed highlights">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Kickfeed Stream</h3>
              {feed && <span className="v4-ov-pill tone-cyan">{feed.posts.length} live posts</span>}
            </div>
            <button type="button" className="link small" onClick={() => onTab("kickfeed")}>
              Full Feed →
            </button>
          </header>

          {featuredPosts.length === 0 ? (
            <p className="muted small">Kickfeed posts will appear as matchdays, transfers, and rumours unfold.</p>
          ) : (
            <div className="v4-ov-list">
              {featuredPosts.map((post) => (
                <article key={post.id} className="v4-ov-post">
                  <div className="v4-ov-post-head">
                    <div className="v4-ov-post-author">
                      <strong>{post.by.name}</strong>
                      <span>{post.by.handle}</span>
                      {post.by.verified && <span className="v4-ov-pill tone-cyan">✓</span>}
                    </div>
                    <span className="muted small">{post.when}</span>
                  </div>
                  <p className="v4-ov-post-body">{post.text}</p>
                  {post.poll && (
                    <div className="v4-ov-poll">
                      <span className="muted small">{post.poll.question}</span>
                      {post.poll.options.map((opt, idx) => {
                        const total = post.poll!.options.reduce((s, o) => s + o.votes, 0);
                        const pct = total > 0 ? Math.round((opt.votes / total) * 100) : 0;
                        const voted = post.poll!.user_vote === idx;
                        return (
                          <button
                            key={opt.label}
                            type="button"
                            className={`v4-ov-poll-opt ${voted ? "is-voted" : ""}`}
                            onClick={() => handleVote(post, idx)}
                          >
                            <span>{opt.label}</span>
                            <span>{pct}%</span>
                          </button>
                        );
                      })}
                    </div>
                  )}
                  <div className="v4-ov-comp-meta">
                    <span>♥ {post.likes} · 💬 {post.comment_count ?? post.comments.length}</span>
                    <button type="button" className="link small" onClick={() => onTab("kickfeed")}>
                      Open thread →
                    </button>
                  </div>
                </article>
              ))}
            </div>
          )}
        </section>
      </div>

      {/* ==================== 3. LOWER BROADCAST RAIL ==================== */}
      <div className="v4-lower-grid">
        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Dressing-Room Grapevine</h3>
            <button type="button" className="link small" onClick={() => onTab("page:grapevine")}>
              Grapevine →
            </button>
          </header>
          {whispers.length === 0 ? (
            <p className="muted small">Quiet around the training ground — no fresh whispers on the grapevine.</p>
          ) : (
            <div className="v4-ov-list">
              {whispers.slice(0, 4).map((w, idx) => (
                <button key={idx} type="button" className="v4-ov-row" onClick={() => onTab("page:grapevine")}>
                  <div className="v4-ov-row-text">
                    <span className="v4-ov-row-title">{w.title}</span>
                    {w.detail && <span className="v4-ov-row-sub">{w.detail}</span>}
                  </div>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Trending &amp; Press Room</h3>
            <button type="button" className="link small" onClick={() => setPressOpen(true)}>
              Press Room →
            </button>
          </header>
          {feed && feed.trending.length > 0 ? (
            <div className="v4-ov-list">
              {feed.trending.slice(0, 4).map((tr) => (
                <button key={tr.tag} type="button" className="v4-ov-row" onClick={() => onTab("kickfeed")}>
                  <span className="v4-ov-row-title">#{tr.tag.replace(/^#/, "")}</span>
                  <span className="v4-ov-pill tone-cyan">{tr.posts} posts</span>
                </button>
              ))}
            </div>
          ) : (
            <p className="muted small">Trending topics will gather here as stories break.</p>
          )}
        </section>

        <OverviewShortcuts
          title="Social Shortcuts"
          actionLabel="Kickfeed"
          actionTab="kickfeed"
          onTab={onTab}
          items={[
            { label: "Newsroom", sub: `${header.news_unread} unread stories`, targetTab: "news" },
            { label: "Kickfeed", sub: `${feed?.unread ?? header.kickfeed_unread ?? 0} new posts`, targetTab: "kickfeed" },
            { label: "Grapevine", sub: "Club whispers & chatter", targetTab: "page:grapevine" },
            { label: "Press Room", sub: header.press_due ? "Conference waiting" : "Speak to the media", onClick: () => setPressOpen(true) },
          ]}
        />
      </div>
    </div>
  );
}
