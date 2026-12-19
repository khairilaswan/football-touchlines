import { useEffect, useState } from "react";
import { api, niceDate } from "../api";
import { kickfeedApi } from "../kickfeed/api";
import type { FeedView } from "../kickfeed/types";
import type { NewsFeed } from "../officeTypes";

export function KickFeedMiniApp({
  refresh,
  onExpandFullScreen,
}: {
  refresh: number;
  onExpandFullScreen: () => void;
}) {
  const [feed, setFeed] = useState<FeedView | null>(null);
  const [loading, setLoading] = useState(false);

  const load = () => {
    setLoading(true);
    kickfeedApi
      .feed("for_you")
      .then(setFeed)
      .catch(() => {})
      .finally(() => setLoading(false));
  };

  useEffect(() => {
    load();
  }, [refresh]);

  const like = async (id: number) => {
    await kickfeedApi.like(id).catch(() => {});
    load();
  };

  return (
    <>
      <div className="phone-app-header">
        <span className="phone-app-title">⚡ KickFeed</span>
        <button type="button" className="small secondary" onClick={onExpandFullScreen}>
          ↗ Full Screen
        </button>
      </div>
      <div className="phone-scroll">
        {loading && !feed && <div className="small muted">Loading KickFeed…</div>}
        {feed?.posts.slice(0, 15).map((p) => (
          <div key={p.id} className="phone-mini-feed-card">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6 }}>
              <div>
                <strong>{p.by.name}</strong>{" "}
                <span className="muted" style={{ fontSize: 10.5 }}>{p.by.handle}</span>
              </div>
              <span className="muted" style={{ fontSize: 10 }}>{p.when}</span>
            </div>
            <div style={{ lineHeight: 1.4 }}>{p.text}</div>
            <div style={{ display: "flex", alignItems: "center", gap: 10, fontSize: 11 }} className="muted">
              <button
                type="button"
                className="link small"
                onClick={() => like(p.id)}
                style={{ fontWeight: p.liked ? 700 : 400 }}
              >
                {p.liked ? "❤️" : "🤍"} {p.likes}
              </button>
              <span>💬 {p.comment_count ?? p.comments.length}</span>
            </div>
          </div>
        ))}
        {feed && feed.posts.length === 0 && (
          <div className="small muted" style={{ textAlign: "center", padding: 18 }}>
            No KickFeed posts yet.
          </div>
        )}
      </div>
    </>
  );
}

export function NewsMiniApp({
  refresh,
  onExpandFullScreen,
  onChanged,
}: {
  refresh: number;
  onExpandFullScreen: () => void;
  onChanged: () => void;
}) {
  const [feed, setFeed] = useState<NewsFeed | null>(null);
  const [openId, setOpenId] = useState<number | null>(null);

  const load = () => {
    api.newsFeed().then(setFeed).catch(() => {});
  };

  useEffect(() => {
    load();
  }, [refresh]);

  const toggle = async (id: number, unread: boolean) => {
    setOpenId((prev) => (prev === id ? null : id));
    if (unread) {
      await api.newsRead(id).catch(() => {});
      load();
      onChanged();
    }
  };

  return (
    <>
      <div className="phone-app-header">
        <span className="phone-app-title">📰 News</span>
        <button type="button" className="small secondary" onClick={onExpandFullScreen}>
          ↗ Full Screen
        </button>
      </div>
      <div className="phone-scroll">
        {!feed && <div className="small muted">Loading headlines…</div>}
        {feed?.items.slice(0, 20).map((item) => {
          const isOpen = openId === item.id;
          return (
            <div
              key={item.id}
              className={`phone-mini-feed-card ${!item.read ? "unread" : ""}`}
              style={{ cursor: "pointer" }}
              onClick={() => toggle(item.id, !item.read)}
            >
              <div style={{ display: "flex", justifyContent: "space-between", gap: 6, fontSize: 10.5 }} className="muted">
                <span>{item.source || item.category}</span>
                <span>{niceDate(item.date, false)}</span>
              </div>
              <strong style={{ fontSize: 12.5 }}>{item.headline}</strong>
              {isOpen && <div style={{ lineHeight: 1.45, marginTop: 2 }}>{item.body}</div>}
            </div>
          );
        })}
        {feed && feed.items.length === 0 && (
          <div className="small muted" style={{ textAlign: "center", padding: 18 }}>
            No news stories yet.
          </div>
        )}
      </div>
    </>
  );
}
