import { useEffect, useMemo, useState } from "react";
import { api, niceDate } from "../../api";
import type { Id } from "../../types";
import type { NewsCategory, NewsFeed, NewsView } from "../../officeTypes";
import Tabs from "../../ui/Tabs";
import { useFollows } from "../../ui/FollowStore";
import { PlayerLink } from "../../ui/GameNav";

type View = "all" | "ours" | "following" | "rumours" | "unread";

const STATUS: Record<string, [string, string]> = {
  open: ["Open", "Still talk, nothing settled"],
  confirmed: ["Confirmed", "The move happened"],
  denied: ["Denied", "No move came of it"],
};

function Reliability({ value }: { value: number }) {
  const cls = value >= 60 ? "high" : value >= 40 ? "mid" : "low";
  return (
    <span className="reliability" data-tip={`How often this outlet's stories turn out true: about ${value}%`}>
      <span className="track">
        <span className={`fill ${cls}`} style={{ width: `${value}%` }} />
      </span>
      <span className="small muted">{value}%</span>
    </span>
  );
}

export default function NewsPanel({
  refresh,
  onChange,
  onPlayer,
}: {
  refresh: number;
  onChange: () => void;
  onPlayer: (id: Id) => void;
}) {
  const [feed, setFeed] = useState<NewsFeed | null>(null);
  const [view, setView] = useState<View>("all");
  const [cat, setCat] = useState<NewsCategory | "any">("any");
  const [open, setOpen] = useState<number | null>(null);
  const [query, setQuery] = useState("");
  const follows = useFollows();

  useEffect(() => {
    api.newsFeed().then(setFeed).catch(() => setFeed(null));
  }, [refresh]);

  const items = useMemo(() => {
    if (!feed) return [];
    const q = query.trim().toLowerCase();
    return feed.items.filter((i) => {
      if (view === "ours" && !i.ours) return false;
      if (view === "following" && !follows.matchesText(`${i.headline} ${i.body}`)) return false;
      if (view === "rumours" && i.category !== "rumour") return false;
      if (view === "unread" && i.read) return false;
      if (cat !== "any" && i.category !== cat) return false;
      if (q && !(i.headline.toLowerCase().includes(q) || i.body.toLowerCase().includes(q))) return false;
      return true;
    });
  }, [feed, view, cat, query, follows]);

  const current = items.find((i) => i.id === open) ?? items[0] ?? null;

  function select(i: NewsView) {
    setOpen(i.id);
    if (!i.read) {
      setFeed((f) =>
        f && {
          ...f,
          items: f.items.map((x) => (x.id === i.id ? { ...x, read: true } : x)),
          unread_ours: Math.max(0, f.unread_ours - (i.ours ? 1 : 0)),
        },
      );
      void api.newsRead(i.id).then(() => {
        if (i.ours) onChange();
      });
    }
  }

  async function readAll() {
    await api.newsRead(null);
    setFeed((f) => f && { ...f, items: f.items.map((x) => ({ ...x, read: true })), unread_ours: 0 });
    onChange();
  }

  if (!feed) return <p className="muted">Loading…</p>;
  const catName = (c: NewsCategory) => feed.categories.find(([k]) => k === c)?.[1] ?? c;
  const rumours = feed.items.filter((i) => i.rumour);

  return (
    <>
      <header className="page-head spread">
        <h1>News</h1>
        <div className="row tight">
          <input className="search" placeholder="Search the news" value={query} onChange={(e) => setQuery(e.target.value)} />
          <button className="secondary" onClick={readAll} disabled={!feed.items.some((i) => !i.read)}>
            Mark all read
          </button>
        </div>
      </header>
      <Tabs<View> header
        tabs={[
          ["all", "All news", undefined, "Every story the desk has filed"],
          ["ours", "Your club", feed.unread_ours || undefined, "Stories that mention your club"],
          ["following", "Following", follows.list.length || undefined, "Stories matching players, clubs or competitions you follow"],
          ["rumours", "Rumour mill", feed.open_rumours_ours || undefined, "Transfer talk, true or not, and how it ended"],
          ["unread", "Unread"],
        ]}
        value={view}
        onChange={(v) => {
          setView(v);
          setOpen(null);
        }}
      />

      {view === "rumours" ? (
        <RumourTable items={rumours} onPlayer={onPlayer} onOpen={(i) => {
            setView("all");
            setCat("any");
            setQuery("");
            select(i);
          }} />
      ) : (
        <>
          <div className="chips">
            <button className={`chip ${cat === "any" ? "active" : ""}`} onClick={() => setCat("any")}>
              Everything
            </button>
            {feed.categories
              .filter(([c]) => c !== "rumour")
              .map(([c, title]) => (
                <button key={c} className={`chip ${cat === c ? "active" : ""}`} onClick={() => setCat(c)}>
                  {title}
                </button>
              ))}
          </div>
          <div className="inbox news">
            <ul className="messages list">
              {items.slice(0, 300).map((i) => {
                const Headline = i.read ? "span" : "strong";
                return (
                  <li key={i.id} className={`${i.read ? "" : "unread"} ${current?.id === i.id ? "active" : ""} imp-${i.importance}`} onClick={() => select(i)}>
                    <span className="muted small">
                      {niceDate(i.date, false)} · <span className={`news-cat cat-${i.category}`}>{catName(i.category)}</span>
                      {i.ours && <span className="tag good">Your club</span>}
                    </span>
                    <Headline className="news-headline">{i.headline}</Headline>
                  </li>
                );
              })}
              {items.length === 0 && <li className="muted">No stories here yet.</li>}
            </ul>
            <article className="card message-body">
              {current ? <Story item={current} catName={catName} onPlayer={onPlayer} /> : <p className="muted">Pick a story.</p>}
            </article>
          </div>
        </>
      )}
    </>
  );
}

function Story({ item, catName }: { item: NewsView; catName: (c: NewsCategory) => string; onPlayer?: (id: Id) => void }) {
  const r = item.rumour;
  return (
    <>
      <p className="muted small">
        <span className={`news-cat cat-${item.category}`}>{catName(item.category)}</span> · {item.source} · {niceDate(item.date)}
      </p>
      <h2>{item.headline}</h2>
      <p>{item.body}</p>
      {r && (
        <div className={`rumour-box ${r.status}`}>
          <div className="spread row tight">
            <strong data-tip={STATUS[r.status][1]}>{STATUS[r.status][0]}</strong>
            <Reliability value={r.reliability} />
          </div>
          <p className="small">
            {r.player}: {r.from_name || "no club"} → {r.to_name}
          </p>
          {r.status !== "open" && (
            <p className="small muted">
              {r.outcome} {r.settled ? `(${niceDate(r.settled, false)})` : ""}{" "}
              {r.real_interest ? "There really was an approach behind the story." : "There was never anything in it."}
            </p>
          )}
        </div>
      )}
      {item.players.length > 0 && (
        <p className="small">
          In this story:{" "}
          {item.players.map(([id, name], k) => (
            <span key={id}>
              {k > 0 && ", "}
              <PlayerLink id={id} name={name} />
            </span>
          ))}
        </p>
      )}
    </>
  );
}

function RumourTable({ items, onOpen }: { items: NewsView[]; onPlayer?: (id: Id) => void; onOpen: (i: NewsView) => void }) {
  const [status, setStatus] = useState<"all" | "open" | "confirmed" | "denied">("all");
  const shown = items.filter((i) => status === "all" || i.rumour?.status === status);
  const settled = items.filter((i) => i.rumour && i.rumour.status !== "open");
  const moved = settled.filter((i) => i.rumour?.status === "confirmed").length;
  const real = settled.filter((i) => i.rumour?.real_interest).length;
  return (
    <>
      <div className="row tight spread">
        <Tabs
          small
          tabs={[
            ["all", "All"],
            ["open", "Open"],
            ["confirmed", "Confirmed"],
            ["denied", "Denied"],
          ]}
          value={status}
          onChange={setStatus}
        />
        <span className="muted small">
          {settled.length > 0
            ? `Of ${settled.length} settled rumours, ${real} had a real approach behind them and ${moved} ended in a move.`
            : "No rumours settled yet."}
        </span>
      </div>
      <table>
        <thead>
          <tr>
            <th>Date</th>
            <th>Player</th>
            <th>Linked with</th>
            <th>Source</th>
            <th>Reliability</th>
            <th>Status</th>
          </tr>
        </thead>
        <tbody>
          {shown.map((i) => {
            const r = i.rumour!;
            return (
              <tr key={i.id} className={i.ours ? "mine" : ""} data-ctx-player={r.player_id} data-ctx-label={r.player}>
                <td className="small">{niceDate(i.date, false)}</td>
                <td>
                  <PlayerLink id={r.player_id} name={r.player} />
                  <div className="small muted">{r.from_name || "No club"}</div>
                </td>
                <td>{r.to_name}</td>
                <td>
                  <button className="link inline" onClick={() => onOpen(i)} data-tip={i.headline}>
                    {i.source}
                  </button>
                </td>
                <td>
                  <Reliability value={r.reliability} />
                </td>
                <td>
                  <span className={`tag ${r.status === "confirmed" ? "good" : r.status === "denied" ? "bad" : ""}`} data-tip={r.outcome || STATUS[r.status][1]}>
                    {STATUS[r.status][0]}
                  </span>
                  {r.real_interest !== null && (
                    <div className="small muted">{r.real_interest ? "Real approach" : "Made up"}</div>
                  )}
                </td>
              </tr>
            );
          })}
          {shown.length === 0 && (
            <tr>
              <td colSpan={6} className="muted">
                Nothing yet. The rumour mill turns on Tuesdays and Fridays in a window, and every day near deadline day.
              </td>
            </tr>
          )}
        </tbody>
      </table>
    </>
  );
}
