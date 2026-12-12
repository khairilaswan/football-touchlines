import { MatchLink } from "../ui/MatchLink";
import { ClubLink, CompetitionLink } from "../ui/GameNav";
import { Fragment, useEffect, useState } from "react";
import Crest from "../components/Crest";
import { isAiLed, kickfeedApi } from "./api";
import Avatar, { fmtCount, Verified } from "./Avatar";
import type { AuthorView, CommentView, PostView, Say } from "./types";
import { ReadAloud } from "../voice/say";

/** Photos already loaded this session, by post id. */
const photos = new Map<number, string>();

export const SAYS: [Say, string, string][] = [
  ["neutral", "Comment", "A plain reply"],
  ["praise", "Praise", "Builds trust with the author; fans like it"],
  ["support", "Support", "Lifts someone who is down"],
  ["banter", "Banter", "Light teasing; most people enjoy it"],
  ["criticise", "Criticise", "Costs trust and can rattle a player in public"],
];

/** Text with @handles and #tags highlighted; @handles open profiles and #tags filter the feed. */
export function Rich({
  text,
  tags,
  onOpen,
  onHashtag,
}: {
  text: string;
  tags: AuthorView[];
  onOpen: (a: AuthorView) => void;
  onHashtag?: (tag: string) => void;
}) {
  const parts = text.split(/([@#][\p{L}\p{N}_]+)/u);
  return (
    <>
      {parts.map((p, i) => {
        if (p.startsWith("@")) {
          const t = tags.find((x) => x.handle.toLowerCase() === p.toLowerCase());
          return t ? (
            <button key={i} type="button" className="kf-mention" onClick={() => onOpen(t)}>
              {p}
            </button>
          ) : (
            <span key={i} className="kf-mention">
              {p}
            </span>
          );
        }
        if (p.startsWith("#")) {
          return onHashtag ? (
            <button key={i} type="button" className="kf-hashtag kf-hashtag-btn" onClick={() => onHashtag(p)}>
              {p}
            </button>
          ) : (
            <span key={i} className="kf-hashtag">
              {p}
            </span>
          );
        }
        return <Fragment key={i}>{p}</Fragment>;
      })}
    </>
  );
}

function Name({ a, onOpen, small }: { a: AuthorView; onOpen: (a: AuthorView) => void; small?: boolean }) {
  return (
    <span className={`kf-name ${small ? "small" : ""}`}>
      <button type="button" className="kf-name-btn" onClick={() => onOpen(a)}>
        {a.name}
      </button>
      {a.verified && <Verified />}
      <span className="kf-handle">{a.handle}</span>
    </span>
  );
}

function ScoreCard({ c }: { c: NonNullable<PostView["card"]> }) {
  const played = c.home_goals !== null && c.away_goals !== null;
  return (
    <div className="kf-score">
      <div className="kf-score-top">
        {c.competition_id ? <CompetitionLink id={c.competition_id} name={c.competition} /> : <span>{c.competition}</span>}
        <span>{played ? "Full time" : c.when}</span>
      </div>
      <div className="kf-score-row">
        <div className="kf-score-team">
          <Crest club={c.home} seed={c.home_kit.crest} primary={c.home_kit.primary} secondary={c.home_kit.secondary} code={c.home_kit.code} size={30} />
          <ClubLink id={c.home} name={c.home_name} />
        </div>
        <div className="kf-score-num">
          <MatchLink fixture={c.fixture} played={played}>{played ? `${c.home_goals} – ${c.away_goals}` : "vs"}</MatchLink>
        </div>
        <div className="kf-score-team away">
          <ClubLink id={c.away} name={c.away_name} />
          <Crest club={c.away} seed={c.away_kit.crest} primary={c.away_kit.primary} secondary={c.away_kit.secondary} code={c.away_kit.code} size={30} />
        </div>
      </div>
      {(c.scorers[0].length > 0 || c.scorers[1].length > 0) && (
        <div className="kf-score-scorers">
          <span>{c.scorers[0].join(", ")}</span>
          <span>{c.scorers[1].join(", ")}</span>
        </div>
      )}
    </div>
  );
}

const uploads = new Map<number, string>();

/** A picture you uploaded: the save keeps only its file name. */
function Upload({ post }: { post: PostView }) {
  const [url, setUrl] = useState<string | null>(post.custom_image ?? uploads.get(post.id) ?? null);
  useEffect(() => {
    if (post.custom_image || !post.upload || uploads.has(post.id)) return;
    kickfeedApi
      .upload(post.id)
      .then((u) => {
        if (u) {
          uploads.set(post.id, u);
          setUrl(u);
        }
      })
      .catch(() => {});
  }, [post.id, post.upload, post.custom_image]);
  if (!url) return null;
  return (
    <div className="kf-photo ready">
      <img src={url} alt="Attached post graphic" />
    </div>
  );
}

function Photo({ post, onChanged }: { post: PostView; onChanged: (p?: PostView) => void }) {
  const ph = post.photo!;
  const [url, setUrl] = useState<string | null>(photos.get(post.id) ?? null);
  const [drawing, setDrawing] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (ph.state === "ready" && !photos.has(post.id)) {
      kickfeedApi
        .photo(post.id)
        .then((u) => {
          if (u) {
            photos.set(post.id, u);
            setUrl(u);
          }
        })
        .catch(() => {});
    }
  }, [post.id, ph.state, ph.file]);
  const develop = () => {
    setDrawing(true);
    setErr(null);
    kickfeedApi
      .draw(post.id)
      .then((u) => {
        if (u) {
          photos.set(post.id, u);
          setUrl(u);
        }
        onChanged();
      })
      .catch((e) => setErr(String(e)))
      .finally(() => setDrawing(false));
  };
  // Once drawn: say why it may not look like the person, if it may not.
  const [note, setNote] = useState<string | null>(null);
  useEffect(() => {
    if (!url) return;
    kickfeedApi
      .likeness(post.id)
      .then(setNote)
      .catch(() => setNote(null));
  }, [url, post.id]);
  if (url) {
    return (
      <>
        <div className="kf-photo ready">
          <img src={url} alt={ph.scene} />
        </div>
        {note && <div className="kf-likeness">ⓘ {note}</div>}
      </>
    );
  }
  return (
    <button type="button" className={`kf-photo placeholder ${drawing ? "drawing" : ""}`} onClick={drawing ? undefined : develop} title="Draw this photo with the image studio">
      <div className="kf-photo-scene">{ph.scene}</div>
      <div className="kf-photo-action">
        {drawing ? (
          <>
            <span className="kf-spinner" /> Developing… (the image studio card shows progress)
          </>
        ) : ph.state === "queued" ? (
          "Waiting for today's automatic photos · click to develop now"
        ) : ph.state === "failed" ? (
          "The photo did not come out · click to try again"
        ) : (
          "Click to develop this photo"
        )}
      </div>
      {err && <div className="kf-photo-err">{err}</div>}
    </button>
  );
}

function CommentRow({
  c,
  post,
  onOpen,
  onReply,
  onChanged,
}: {
  c: CommentView;
  post: PostView;
  onOpen: (a: AuthorView) => void;
  onReply: (c: CommentView) => void;
  onChanged: (p?: PostView) => void;
}) {
  const like = () => kickfeedApi.likeComment(post.id, c.id).then((d) => onChanged(d.post ?? undefined));
  return (
    <div className={`kf-comment ${c.reply_to ? "reply" : ""} ${c.own ? "own" : ""}`}>
      <Avatar a={c.by} size={28} onClick={() => onOpen(c.by)} />
      <div className="kf-comment-body">
        <div className="kf-bubble">
          <Name a={c.by} onOpen={onOpen} small />
          <div className="kf-comment-text">
            <Rich text={c.text} tags={[]} onOpen={onOpen} />
          </div>
        </div>
        <div className="kf-comment-meta">
          <span>{c.when}</span>
          {!c.own && (
            <button type="button" className={`kf-link ${c.liked ? "on" : ""}`} onClick={like}>
              {c.liked ? "Liked" : "Like"}
            </button>
          )}
          {!c.own && (
            <button type="button" className="kf-link" onClick={() => onReply(c)}>
              Reply
            </button>
          )}
          {c.likes > 0 && (
            <span className="kf-mini-likes" data-tip={c.liked_by.length ? `Liked by ${c.liked_by.join(", ")}${c.likes > c.liked_by.length ? ` and ${fmtCount(c.likes - c.liked_by.length)} others` : ""}` : undefined}>
              ♥ {fmtCount(c.likes)}
              {c.own && c.liked_by.length > 0 && <span className="kf-liked-by"> · {c.liked_by[0]}{c.liked_by.length > 1 ? ` +${c.liked_by.length - 1}` : ""}</span>}
            </span>
          )}
          {!c.own && <ReadAloud by={c.by} text={c.text} />}
        </div>
      </div>
    </div>
  );
}

/** One post: author, words, photo or score card, polls, quotes, likes and comments. */
export default function PostCard({
  post,
  onOpen,
  onChanged,
  onNotice,
  onHashtag,
  me,
}: {
  post: PostView;
  me: AuthorView;
  onOpen: (a: AuthorView) => void;
  onChanged: (p?: PostView) => void;
  onNotice: (s: string) => void;
  onHashtag?: (tag: string) => void;
}) {
  const count = post.comment_count ?? post.comments.length;
  const [open, setOpen] = useState(count > 0 && count <= 3);
  const [all, setAll] = useState(false);
  const [text, setText] = useState("");
  const led = isAiLed();
  const [say, setSay] = useState<Say | null>(led ? null : "neutral");
  const [replyTo, setReplyTo] = useState<CommentView | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const [quoting, setQuoting] = useState(false);
  const [quoteText, setQuoteText] = useState("");
  const [quoteSay, setQuoteSay] = useState<Say>("neutral");
  const [voting, setVoting] = useState(false);
  const [managing, setManaging] = useState(false);

  const like = () =>
    kickfeedApi
      .like(post.id)
      .then((d) => {
        onChanged(d.post ?? undefined);
        if (d.said) onNotice(d.said);
      })
      .catch((e) => onNotice(String(e)));
  const send = () => {
    if (!text.trim()) return;
    setBusy(true);
    setErr(null);
    // Answering a comment: that person replies, while the @handle stays at the start.
    const to = replyTo && text.trim().toLowerCase().startsWith(replyTo.by.handle.toLowerCase()) ? replyTo.id : null;
    kickfeedApi
      .comment(post.id, text.trim(), say, to)
      .then((d) => {
        setText("");
        setReplyTo(null);
        setSay(led ? null : "neutral");
        setOpen(true);
        onChanged(d.post ?? undefined);
        if (d.said) onNotice(d.said);
      })
      .catch((e) => setErr(String(e)))
      .finally(() => setBusy(false));
  };
  const sendQuote = () => {
    if (!quoteText.trim()) return;
    setBusy(true);
    kickfeedApi
      .quote(post.id, quoteText.trim(), quoteSay)
      .then((d) => {
        setQuoteText("");
        setQuoting(false);
        if (d.said) onNotice(d.said);
        onChanged();
      })
      .catch((e) => onNotice(String(e)))
      .finally(() => setBusy(false));
  };
  const vote = (idx: number) => {
    if (voting) return;
    setVoting(true);
    kickfeedApi
      .vote(post.id, idx)
      .then((d) => {
        onChanged(d.post ?? undefined);
        if (d.said) onNotice(d.said);
      })
      .catch((e) => onNotice(String(e)))
      .finally(() => setVoting(false));
  };
  const manage = (action: "warn" | "fine" | "delete_request") => {
    setManaging(true);
    kickfeedApi
      .managePost(post.id, action)
      .then((d) => {
        if (d.said) onNotice(d.said);
        onChanged(action === "delete_request" ? undefined : (d.post ?? undefined));
      })
      .catch((e) => onNotice(String(e)))
      .finally(() => setManaging(false));
  };
  const ask = () => {
    setAsking(true);
    kickfeedApi
      .ask(post.id)
      .then((d) => {
        onChanged(d.post ?? undefined);
        if (d.said) onNotice(d.said);
      })
      .catch((e) => onNotice(String(e)))
      .finally(() => setAsking(false));
  };
  const remove = () => kickfeedApi.remove(post.id).then(() => onChanged());

  const shown = all ? post.comments : post.comments.slice(-3);
  // A collapsed card holds only the top comments: fetch the rest first.
  const showAll = () => {
    if (post.comments.length >= count) {
      setAll(true);
      return;
    }
    kickfeedApi
      .post(post.id)
      .then((p) => {
        onChanged(p);
        setAll(true);
      })
      .catch(() => setAll(true));
  };
  const likedBy = post.liked_by.slice(0, 2);
  const pollTotal = post.poll ? post.poll.options.reduce((s, o) => s + o.votes, 0) : 0;

  return (
    <article className={`kf-post tone-${post.tone} ${post.importance >= 8 ? "big" : ""}`}>
      <header className="kf-post-head">
        <Avatar a={post.by} onClick={() => onOpen(post.by)} />
        <div className="kf-post-who">
          <Name a={post.by} onOpen={onOpen} />
          <div className="kf-post-sub">
            <span>{post.by.role}</span>
            <span className="dot">·</span>
            <span>{post.when}</span>
            {post.ai && (
              <span className="kf-ai" title="Worded by the AI">
                AI
              </span>
            )}
          </div>
        </div>
        <span className={`kf-kind kind-${post.kind}`}>{post.kind_label}</span>
        {post.by.author.kind !== "user" && <ReadAloud by={post.by} text={post.text} />}
      </header>
      <div className="kf-text">
        <Rich text={post.text} tags={post.tags} onOpen={onOpen} onHashtag={onHashtag} />
      </div>
      {post.quote && (
        <div className="kf-quote-box">
          <div className="kf-quote-head">
            <strong>{post.quote.by_name}</strong> <span className="muted small">{post.quote.by_handle} · {post.quote.when}</span>
          </div>
          <div className="kf-quote-text">{post.quote.text}</div>
        </div>
      )}
      {post.card && <ScoreCard c={post.card} />}
      {(post.custom_image || post.upload) && <Upload post={post} />}
      {post.photo && <Photo post={post} onChanged={onChanged} />}
      {post.poll && (
        <div className="kf-poll">
          <div className="kf-poll-q">📊 {post.poll.question}</div>
          <div className="kf-poll-opts">
            {post.poll.options.map((opt, idx) => {
              const pct = pollTotal > 0 ? Math.round((opt.votes * 100) / pollTotal) : 0;
              const voted = post.poll?.user_vote !== null && post.poll?.user_vote !== undefined;
              const picked = post.poll?.user_vote === idx;
              return (
                <button
                  key={idx}
                  type="button"
                  className={`kf-poll-opt ${picked ? "picked" : ""}`}
                  disabled={voted || voting}
                  onClick={() => vote(idx)}
                >
                  {voted && <span className="kf-poll-bar" style={{ width: `${pct}%` }} />}
                  <span className="kf-poll-lbl">
                    {picked ? "✓ " : ""}
                    {opt.label}
                  </span>
                  {voted && <span className="kf-poll-pct">{pct}%</span>}
                </button>
              );
            })}
          </div>
          <div className="muted small">{pollTotal.toLocaleString()} votes</div>
        </div>
      )}
      {post.managed_action && (
        <div className="kf-managed-badge">⚖️ Club action: {post.managed_action}</div>
      )}
      {(post.likes > 0 || count > 0) && (
        <div className="kf-counts">
          <span>
            {post.likes > 0 && (
              <>
                <span className="kf-heart-dot">♥</span> {likedBy.length ? `${likedBy.join(", ")}${post.likes > likedBy.length ? ` and ${fmtCount(post.likes - likedBy.length)} others` : ""}` : fmtCount(post.likes)}
              </>
            )}
          </span>
          {count > 0 && (
            <button type="button" className="kf-link" onClick={() => setOpen(!open)}>
              {count} comment{count === 1 ? "" : "s"}
            </button>
          )}
        </div>
      )}
      <div className="kf-actions">
        {!post.own && (
          <button type="button" className={`kf-act ${post.liked ? "on" : ""}`} onClick={like}>
            <span className="kf-heart">{post.liked ? "♥" : "♡"}</span> {post.liked ? "Liked" : "Like"}
          </button>
        )}
        <button type="button" className="kf-act" onClick={() => setOpen(!open)}>
          <span>💬</span> Comment
        </button>
        <button type="button" className={`kf-act ${quoting ? "on" : ""}`} onClick={() => setQuoting(!quoting)} title="Quote-post this onto your timeline">
          <span>🔁</span> Quote
        </button>
        {post.can_ask && (
          <button type="button" className="kf-act" onClick={ask} disabled={asking || post.asked} title="Ask your staff what they read into this post">
            <span>🔎</span> {post.asked ? "Staff asked" : asking ? "Asking…" : "Ask staff"}
          </button>
        )}
        {post.can_manage && (
          <span className="kf-manage-bar">
            <button type="button" className="kf-act" disabled={managing} onClick={() => manage("warn")} title="Warn player privately about social media conduct">
              ⚠️ Warn
            </button>
            <button type="button" className="kf-act danger" disabled={managing} onClick={() => manage("fine")} title="Fine 1 week's wages">
              💸 Fine
            </button>
            <button type="button" className="kf-act danger" disabled={managing} onClick={() => manage("delete_request")} title="Order player to delete this post">
              🗑 Order delete
            </button>
          </span>
        )}
        {post.own && (
          <button type="button" className="kf-act danger" onClick={remove} title="Delete the post (people may already have seen it)">
            Delete
          </button>
        )}
      </div>
      {quoting && (
        <div className="kf-quote-composer">
          <input
            value={quoteText}
            onChange={(e) => setQuoteText(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && sendQuote()}
            placeholder={`Add your take on ${post.by.name}'s post…`}
            maxLength={240}
          />
          <div className="kf-say">
            {SAYS.map(([k, label]) => (
              <button
                key={k}
                type="button"
                className={`kf-chip say-${k} ${quoteSay === k ? "on" : ""}`}
                onClick={() => setQuoteSay(k)}
              >
                {label}
              </button>
            ))}
            <button type="button" className="primary kf-send" onClick={sendQuote} disabled={busy || !quoteText.trim()}>
              Quote-post
            </button>
          </div>
        </div>
      )}
      {open && (
        <div className="kf-comments">
          {count > shown.length && !all && (
            <button type="button" className="kf-link more" onClick={showAll}>
              View all {count} comments
            </button>
          )}
          {shown.map((c) => (
            <CommentRow
              key={c.id}
              c={c}
              post={post}
              onOpen={onOpen}
              onChanged={onChanged}
              onReply={(x) => {
                setText(`${x.by.handle} `);
                setReplyTo(x);
              }}
            />
          ))}
          <div className="kf-reply">
            <Avatar a={me} size={28} />
            <div className="kf-reply-box">
              <input
                value={text}
                onChange={(e) => setText(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && send()}
                placeholder={`Reply to ${post.by.name}…`}
                maxLength={280}
              />
              <div className="kf-say">
                {SAYS.filter(([k]) => !led || k !== "neutral").map(([k, label, tip]) => (
                  <button
                    key={k}
                    type="button"
                    className={`kf-chip say-${k} ${say === k ? "on" : ""}`}
                    onClick={() => setSay(led && say === k ? null : k)}
                    data-tip={led ? `${tip}. Only a hint: they read what you wrote` : tip}
                  >
                    {label}
                  </button>
                ))}
                <button type="button" className="primary kf-send" onClick={send} disabled={busy || !text.trim()}>
                  {busy ? (led ? "Reading…" : "…") : "Send"}
                </button>
              </div>
              {led && (
                <div className="kf-led-hint">
                  {replyTo ? `${replyTo.by.name} will answer. ` : ""}They read what you wrote and decide how they take it. A tone is only a hint.
                </div>
              )}
              {err && <div className="error small">{err}</div>}
            </div>
          </div>
        </div>
      )}
    </article>
  );
}
