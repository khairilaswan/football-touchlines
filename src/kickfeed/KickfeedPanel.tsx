import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import Modal from "../ui/Modal";
import Tabs from "../ui/Tabs";
import { useGameNav } from "../ui/GameNav";
import { isAiLed, kickfeedApi, setAiLed } from "./api";
import Avatar, { fmtCount, Verified } from "./Avatar";
import PostCard from "./PostCard";
import type { AuthorView, FeedTab, FeedView, OwnKind, PostView, ProfileView, Settings, Suggestion, Suggestions } from "./types";
import "./kickfeed.css";

const KINDS: [OwnKind, string, string, string][] = [
  ["status", "Status", "What's on your mind?", "A plain update for your followers"],
  ["praise", "Praise a player", "Big shout out to…", "Tag one of your players: trust and confidence for him, fans love it"],
  ["thanks", "Thank the fans", "Thank you for the support today…", "Lifts the fans' mood (counts once every few days)"],
  ["reply_critics", "Answer critics", "To everyone writing us off…", "Can rally the fans, or backfire"],
  ["tease", "Tease a signing", "Something big is coming 👀", "Hype now; land a signing within two weeks or the fans will remember"],
  ["criticise", "Criticise", "Not good enough today…", "Public criticism: costs trust, can rattle the player. Criticising the board costs board confidence"],
];

function moodClass(m: number) {
  if (m <= -40) return "bad";
  if (m < -10) return "low";
  if (m >= 40) return "great";
  if (m > 10) return "good";
  return "flat";
}

function Composer({ me, people, onPosted, onNotice }: { me: AuthorView; people: AuthorView[]; onPosted: () => void; onNotice: (s: string) => void }) {
  const led = isAiLed();
  const [kind, setKind] = useState<OwnKind | null>(led ? null : "status");
  const [text, setText] = useState("");
  const [tags, setTags] = useState<AuthorView[]>([]);
  const [photo, setPhoto] = useState(false);
  const [customImage, setCustomImage] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);
  const [q, setQ] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const imgInput = useRef<HTMLInputElement>(null);
  const k = KINDS.find((x) => x[0] === (kind ?? "status"))!;
  const found = useMemo(() => {
    const f = q.trim().toLowerCase();
    return people.filter((p) => !tags.some((t) => t.key === p.key) && (!f || p.name.toLowerCase().includes(f) || p.handle.toLowerCase().includes(f))).slice(0, 8);
  }, [people, tags, q]);
  const pickFile = (file?: File | null) => {
    if (!file) return;
    if (file.size > 4 * 1024 * 1024) {
      setErr("Image must be under 4 MB.");
      return;
    }
    const r = new FileReader();
    r.onload = () => {
      setCustomImage(String(r.result));
      setPhoto(false);
      setErr(null);
    };
    r.readAsDataURL(file);
  };
  const post = () => {
    if (!text.trim()) return;
    setBusy(true);
    setErr(null);
    kickfeedApi
      .publish(
        kind,
        text.trim(),
        tags.map((t) => t.author),
        photo,
        customImage,
      )
      .then((d) => {
        setText("");
        setTags([]);
        setPhoto(false);
        setCustomImage(null);
        setKind(led ? null : "status");
        if (d.said) onNotice(d.said);
        onPosted();
      })
      .catch((e) => setErr(String(e)))
      .finally(() => setBusy(false));
  };
  return (
    <div className="kf-card kf-composer">
      <div className="kf-composer-top">
        <Avatar a={me} size={44} />
        <textarea value={text} onChange={(e) => setText(e.target.value)} placeholder={k[2]} maxLength={280} rows={text.length > 80 ? 4 : 2} />
      </div>
      {customImage && (
        <div className="kf-custom-preview">
          <img src={customImage} alt="Upload preview" />
          <button type="button" className="secondary small" onClick={() => setCustomImage(null)}>
            × Remove photo
          </button>
        </div>
      )}
      {tags.length > 0 && (
        <div className="kf-tags">
          {tags.map((t) => (
            <span key={t.key} className="kf-tag">
              {t.handle}
              <button type="button" onClick={() => setTags(tags.filter((x) => x.key !== t.key))} aria-label="Remove">
                ×
              </button>
            </span>
          ))}
        </div>
      )}
      {picking && (
        <div className="kf-picker">
          <input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder="Tag someone…" />
          <div className="kf-picker-list">
            {found.map((p) => (
              <button
                key={p.key}
                type="button"
                className="kf-picker-row"
                onClick={() => {
                  setTags([...tags, p]);
                  setQ("");
                  setPicking(false);
                }}
              >
                <Avatar a={p} size={26} />
                <span>{p.name}</span>
                <span className="muted small">{p.role}</span>
              </button>
            ))}
            {!found.length && <div className="muted small">Nobody by that name.</div>}
          </div>
        </div>
      )}
      <div className="kf-kinds">
        {KINDS.map(([key, label, , tip]) => (
          <button
            key={key}
            type="button"
            className={`kf-chip ${kind === key ? "on" : ""}`}
            onClick={() => setKind(led && kind === key ? null : key)}
            data-tip={led ? `${tip}. Only a hint: the AI reads your words` : tip}
          >
            {label}
          </button>
        ))}
      </div>
      <div className="kf-composer-bar">
        <div className="kf-composer-tools">
          <button type="button" className={`kf-tool ${picking ? "on" : ""}`} onClick={() => setPicking(!picking)} data-tip="Tag a person or a club">
            @ Tag
          </button>
          <button type="button" className={`kf-tool ${photo ? "on" : ""}`} onClick={() => { setPhoto(!photo); if (!photo) setCustomImage(null); }} data-tip="Add an AI photo drawn by the Image Studio">
            ✨ AI Photo
          </button>
          <button type="button" className={`kf-tool ${customImage ? "on" : ""}`} onClick={() => imgInput.current?.click()} data-tip="Upload any image or Studio graphic to attach to your post">
            📷 Upload
          </button>
          <input ref={imgInput} type="file" accept="image/*" style={{ display: "none" }} onChange={(e) => pickFile(e.target.files?.[0])} />
          <span className="kf-hint">
            {led && !kind ? "The fans, the board and anyone you tag read it and react. Pick a type only as a hint." : k[3]}
          </span>
        </div>
        <div className="kf-composer-send">
          <span className={`kf-left ${text.length > 250 ? "warn" : ""}`}>{280 - text.length}</span>
          <button type="button" className="primary" onClick={post} disabled={busy || !text.trim()}>
            {busy ? (led ? "Posting… people are reading" : "Posting…") : "Post"}
          </button>
        </div>
      </div>
      {err && <div className="error small">{err}</div>}
    </div>
  );
}

function Draft({ post, onDone, onNotice }: { post: PostView; onDone: () => void; onNotice: (s: string) => void }) {
  const [text, setText] = useState(post.text);
  const [editing, setEditing] = useState(false);
  const approve = () =>
    kickfeedApi
      .approve(post.id, text !== post.text ? text : undefined)
      .then((d) => {
        if (d.said) onNotice(d.said);
        onDone();
      })
      .catch((e) => onNotice(String(e)));
  const scrap = () => kickfeedApi.remove(post.id).then(onDone);
  return (
    <div className="kf-draft">
      <div className="kf-draft-head">
        <Avatar a={post.by} size={28} />
        <div>
          <strong>{post.by.name}</strong>
          <div className="muted small">{post.kind_label} · waiting for your approval</div>
        </div>
      </div>
      {editing ? <textarea value={text} onChange={(e) => setText(e.target.value)} rows={4} maxLength={280} /> : <p className="kf-draft-text">{text}</p>}
      <div className="kf-draft-actions">
        <button type="button" className="primary small" onClick={approve}>
          Approve
        </button>
        <button type="button" className="secondary small" onClick={() => setEditing(!editing)}>
          {editing ? "Done" : "Edit"}
        </button>
        <button type="button" className="secondary small" onClick={scrap}>
          Scrap
        </button>
      </div>
    </div>
  );
}

function ProfileModal({ a, me, onClose, onOpen, onNotice }: { a: AuthorView; me: AuthorView; onClose: () => void; onOpen: (a: AuthorView) => void; onNotice: (s: string) => void }) {
  const [p, setP] = useState<ProfileView | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const nav = useGameNav();
  const load = useCallback(() => {
    kickfeedApi
      .profile(a.author)
      .then(setP)
      .catch((e) => setErr(String(e)));
  }, [a.key]);
  useEffect(load, [load]);
  const by = p?.by ?? a;
  const openGame = () => {
    if (!nav) return;
    if (by.author.kind === "club") nav.openClub(by.author.id);
    else if (by.author.kind === "player") nav.openPlayer(by.author.id);
    else if (by.who) nav.openNpc(by.who);
    onClose();
  };
  const banner = by.kit ? { background: `linear-gradient(120deg, ${by.kit.primary}, ${by.kit.secondary})` } : undefined;
  return (
    <Modal onClose={onClose} size="wide" className="kf-profile-modal">
      <div className="kf-profile">
        <div className="kf-profile-banner" style={banner} />
        <div className="kf-profile-head">
          <Avatar a={by} size={84} />
          <div className="kf-profile-names">
            <h2>
              {by.name} {by.verified && <Verified />}
            </h2>
            <div className="muted">
              {by.handle} · {by.role}
            </div>
          </div>
          {p?.can_follow && (
            <button
              type="button"
              className={p.followed ? "secondary" : "primary"}
              onClick={() =>
                kickfeedApi
                  .follow(by.author, !p.followed)
                  .then((on) => {
                    onNotice(on ? `You follow ${by.name} now: their posts show in For you and Following.` : `You no longer follow ${by.name}.`);
                    load();
                  })
                  .catch((e) => onNotice(String(e)))
              }
            >
              {p.followed ? "Following ✓" : "Follow"}
            </button>
          )}
          {nav && by.author.kind !== "fan" && by.author.kind !== "user" && (
            <button type="button" className="secondary" onClick={openGame}>
              Open in game
            </button>
          )}
        </div>
        {p && (
          <>
            <p className="kf-bio">{p.bio}</p>
            <div className="kf-profile-stats">
              <span>
                <strong>{fmtCount(p.post_count)}</strong> posts
              </span>
              <span>
                <strong>{fmtCount(by.followers)}</strong> followers
              </span>
              <span>
                <strong>{fmtCount(p.following)}</strong> following
              </span>
            </div>
            {p.notes.length > 0 && (
              <div className="kf-profile-notes">
                {p.notes.map((n, i) => (
                  <div key={i}>{n}</div>
                ))}
              </div>
            )}
            <div className="kf-profile-posts">
              {p.posts.map((x) => (
                <PostCard key={x.id} post={x} me={me} onOpen={onOpen} onChanged={load} onNotice={onNotice} />
              ))}
              {!p.posts.length && <p className="muted">No posts yet.</p>}
            </div>
          </>
        )}
        {err && <p className="error">{err}</p>}
        {!p && !err && <p className="muted">Loading…</p>}
      </div>
    </Modal>
  );
}

function SettingsModal({ s, onClose, onSave }: { s: Settings; onClose: () => void; onSave: (s: Settings) => void }) {
  const [v, setV] = useState(s);
  return (
    <Modal
      title="Kickfeed settings"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="secondary" onClick={onClose}>
            Cancel
          </button>
          <button
            type="button"
            className="primary"
            onClick={() => {
              onSave(v);
              onClose();
            }}
          >
            Save
          </button>
        </>
      }
    >
      <div className="kf-settings">
        <label className="kf-setting">
          <input type="checkbox" checked={!v.off} onChange={(e) => setV({ ...v, off: !e.target.checked })} />
          <div>
            <strong>Kickfeed on</strong>
            <div className="muted small">When off, nobody posts. Fans still react to results in the stadium.</div>
          </div>
        </label>
        <label className="kf-setting">
          <input type="checkbox" checked={v.ai_words} onChange={(e) => setV({ ...v, ai_words: e.target.checked })} />
          <div>
            <strong>AI words for big posts</strong>
            <div className="muted small">Important posts and replies to you are rewritten by the AI when you press Continue. Everyday posts use built-in lines, so this costs little.</div>
          </div>
        </label>
        <div className="kf-setting col">
          <strong>Photos</strong>
          <div className="kf-seg">
            {(
              [
                ["off", "No photos"],
                ["click", "When I click"],
                ["auto", "Big moments automatically"],
              ] as const
            ).map(([k, l]) => (
              <button key={k} type="button" className={v.pictures === k ? "on" : ""} onClick={() => setV({ ...v, pictures: k })}>
                {l}
              </button>
            ))}
          </div>
          <div className="muted small">Photos are drawn one at a time by the image studio, in the background. "Rest the AI while a picture is drawing" is respected.</div>
        </div>
        {v.pictures === "auto" && (
          <div className="kf-setting col">
            <strong>Automatic photos a day</strong>
            <div className="kf-seg">
              {[null, 1, 2, 3, 5, 8].map((n) => (
                <button key={String(n)} type="button" className={v.picture_cap === n ? "on" : ""} onClick={() => setV({ ...v, picture_cap: n })}>
                  {n === null ? "By AI intensity" : n}
                </button>
              ))}
            </div>
          </div>
        )}
        <label className="kf-setting">
          <input type="checkbox" checked={v.other_clubs} onChange={(e) => setV({ ...v, other_clubs: e.target.checked })} />
          <div>
            <strong>Show other clubs</strong>
            <div className="muted small">Posts from rival players, managers and their fans in For you.</div>
          </div>
        </label>
      </div>
    </Modal>
  );
}

/** Who you follow, and people worth following: the big names in your league and the world, your shortlist, the other clubs. */
function FollowSuggestions({ onOpen, onNotice }: { onOpen: (a: AuthorView) => void; onNotice: (s: string) => void }) {
  const [s, setS] = useState<Suggestions | null>(null);
  const [open, setOpen] = useState(false);
  const load = useCallback(() => {
    kickfeedApi.suggestions().then(setS).catch(() => setS(null));
  }, []);
  useEffect(load, [load]);
  if (!s) return null;
  const toggle = (x: Suggestion) =>
    kickfeedApi
      .follow(x.author.author, !x.following)
      .then((on) => {
        onNotice(on ? `You follow ${x.author.name} now.` : `You no longer follow ${x.author.name}.`);
        load();
      })
      .catch((e) => onNotice(String(e)));
  return (
    <section className="kf-suggest card">
      <div className="row spread">
        <strong>
          {s.following.length ? `You follow ${s.following.length} outside your club` : "Follow players and clubs outside your club"}
        </strong>
        <button type="button" className="link small" onClick={() => setOpen(!open)}>
          {open ? "Hide suggestions" : "Who to follow"}
        </button>
      </div>
      {s.following.length > 0 && (
        <div className="kf-following-row">
          {s.following.map((a) => (
            <button key={a.key} type="button" className="kf-chip" onClick={() => onOpen(a)} data-tip={a.role}>
              <Avatar a={a} size={22} /> {a.name}
            </button>
          ))}
        </div>
      )}
      {open &&
        s.groups.map(([title, list]) =>
          list.length === 0 ? null : (
            <div key={title} className="kf-suggest-group">
              <h4>{title}</h4>
              <div className="kf-suggest-list">
                {list.map((x) => (
                  <div key={x.author.key} className="kf-suggest-item">
                    <Avatar a={x.author} size={34} onClick={() => onOpen(x.author)} />
                    <div className="kf-suggest-name">
                      <button type="button" className="link" onClick={() => onOpen(x.author)}>
                        {x.author.name}
                      </button>
                      <div className="muted small">
                        {x.reason} · {fmtCount(x.author.followers)} followers
                      </div>
                    </div>
                    <button type="button" className={`small ${x.following ? "secondary" : "primary"}`} onClick={() => toggle(x)}>
                      {x.following ? "Following ✓" : "Follow"}
                    </button>
                  </div>
                ))}
              </div>
            </div>
          ),
        )}
    </section>
  );
}

/** World > Kickfeed: the game's own social network. */
export default function KickfeedPanel({ refresh, onRead }: { refresh?: number; onRead?: () => void }) {
  const [tab, setTab] = useState<FeedTab>("for_you");
  const [v, setV] = useState<FeedView | null>(null);
  const [extra, setExtra] = useState<PostView[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [profile, setProfile] = useState<AuthorView | null>(null);
  const [settings, setSettings] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [notesOpen, setNotesOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [searchDraft, setSearchDraft] = useState("");
  const timer = useRef<number>();

  const load = useCallback(() => {
    kickfeedApi
      .feed(tab, undefined, query || null)
      .then((f) => {
        setAiLed(f.ai_led);
        setV(f);
        setExtra([]);
        setError(null);
      })
      .catch((e) => setError(String(e)));
  }, [tab, query]);
  useEffect(load, [load, refresh]);
  useEffect(() => {
    const un = listen("kickfeed-changed", () => load());
    return () => {
      un.then((f) => f()).catch(() => {});
    };
  }, [load]);

  const filterBy = (tag: string) => {
    setQuery(tag);
    setSearchDraft(tag);
  };

  const say = (s: string) => {
    setNotice(s);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setNotice(null), 6000);
  };
  const replace = (p?: PostView) => {
    if (!p) return load();
    setV((f) => (f ? { ...f, posts: f.posts.map((x) => (x.id === p.id ? p : x)) } : f));
    setExtra((xs) => xs.map((x) => (x.id === p.id ? p : x)));
  };
  const more = () => {
    const all = [...(v?.posts ?? []), ...extra];
    const last = all[all.length - 1];
    if (!last) return;
    kickfeedApi.feed(tab, last.id, query || null).then((f) => {
      setExtra((xs) => [...xs, ...f.posts]);
      setV((x) => (x ? { ...x, more: f.more } : x));
    });
  };
  const openNotes = () => {
    setNotesOpen(!notesOpen);
    if (!notesOpen && v?.unread) {
      kickfeedApi.readNotes().then(() => {
        setV((x) => (x ? { ...x, unread: 0 } : x));
        onRead?.();
      });
    }
  };

  if (error) return <p className="error">{error}</p>;
  if (!v) return <p className="muted">Loading Kickfeed…</p>;
  const posts = [...v.posts, ...extra];
  const mood = moodClass(v.fan_mood);
  return (
    <div className="kf-wrap">
      <Tabs
        header
        value={tab}
        onChange={setTab}
        tabs={[
          ["for_you", "For you", undefined, "Everyone you follow: your club, your players, rivals, fans and the press"],
          ["following", "Following", undefined, "People and clubs you follow outside your club, big results from your league and the top leagues, and suggestions"],
          ["club", "Club", undefined, "Your club's people and the official account"],
          ["fans", "Fans", undefined, "What the supporters are saying"],
          ["media", "Media", undefined, "Journalists, rumours and stories"],
          ["mine", "My posts", v.my_posts || undefined, "Your own posts and the replies to them"],
        ]}
      />
      <div className="kf-page">
      <div className="kf-side left">
        <div className="kf-card kf-me">
          <div className="kf-me-banner" />
          <Avatar a={v.me} size={64} onClick={() => setProfile(v.me)} />
          <div className="kf-me-name">
            {v.me.name} {v.me.verified && <Verified />}
          </div>
          <div className="muted small">{v.me.handle}</div>
          <div className="kf-me-stats">
            <div>
              <strong>{fmtCount(v.me.followers)}</strong>
              <span>Followers</span>
            </div>
            <div>
              <strong>{v.my_posts}</strong>
              <span>Posts</span>
            </div>
          </div>
        </div>
        <div className="kf-card kf-notes-card">
          <button type="button" className="kf-notes-btn" onClick={openNotes}>
            <span>🔔 Notifications</span>
            {v.unread > 0 && <span className="badge">{v.unread}</span>}
          </button>
          {notesOpen && (
            <div className="kf-notes">
              {v.notes.map((n, i) => (
                <div key={i} className={`kf-note ${n.read ? "" : "new"}`}>
                  <div>{n.text}</div>
                  <div className="muted small">{n.when}</div>
                </div>
              ))}
              {!v.notes.length && <div className="muted small">Nothing yet. Post, comment or get tagged and it shows here.</div>}
            </div>
          )}
        </div>
        <div className="kf-card kf-usage">
          <h4>Today</h4>
          <div className="kf-usage-row">
            <span>AI-worded posts</span>
            <strong>{v.words_today}</strong>
          </div>
          <div className="kf-usage-row">
            <span>Automatic photos</span>
            <strong>{v.settings.pictures === "auto" ? v.pictures_today : "off"}</strong>
          </div>
          <button type="button" className="kf-link" onClick={() => setSettings(true)}>
            ⚙ Kickfeed settings
          </button>
        </div>
      </div>

      <div className="kf-main">
        <div className="kf-card kf-search-bar">
          <input
            type="search"
            value={searchDraft}
            onChange={(e) => setSearchDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") setQuery(searchDraft.trim());
            }}
            placeholder="Search posts, #hashtags, players or clubs…"
          />
          <button type="button" className="secondary small" onClick={() => setQuery(searchDraft.trim())}>
            Search
          </button>
          {query && (
            <button
              type="button"
              className="secondary small"
              onClick={() => {
                setQuery("");
                setSearchDraft("");
              }}
            >
              × Clear ({query})
            </button>
          )}
        </div>
        {v.settings.off && (
          <div className="kf-card kf-off">
            Kickfeed is switched off, so nobody is posting.{" "}
            <button type="button" className="kf-link" onClick={() => setSettings(true)}>
              Turn it on
            </button>
          </div>
        )}
        {notice && (
          <div className="kf-notice" role="status">
            {notice}
          </div>
        )}
        {tab === "following" && !query && <FollowSuggestions onOpen={setProfile} onNotice={say} />}
        {(tab === "for_you" || tab === "mine") && !query && <Composer me={v.me} people={v.people} onPosted={load} onNotice={say} />}
        {v.drafts.length > 0 && tab !== "fans" && tab !== "media" && !query && (
          <div className="kf-card kf-drafts">
            <h4>Club announcements to approve</h4>
            {v.drafts.map((d) => (
              <Draft key={d.id} post={d} onDone={load} onNotice={say} />
            ))}
          </div>
        )}
        {posts.map((p) => (
          <PostCard key={p.id} post={p} me={v.me} onOpen={setProfile} onChanged={replace} onNotice={say} onHashtag={filterBy} />
        ))}
        {!posts.length && (
          <div className="kf-card kf-empty">
            {query ? `No posts matching "${query}".` : "Nothing here yet. Press Continue and people will start posting about what happens."}
          </div>
        )}
        {v.more && (
          <button type="button" className="kf-more" onClick={more}>
            Show older posts
          </button>
        )}
      </div>

      <div className="kf-side right">
        <div className={`kf-card kf-mood ${mood}`}>
          <h4>Fan mood</h4>
          <div className="kf-mood-word">{v.fan_word}</div>
          <div className="kf-mood-bar">
            <span style={{ left: `${(v.fan_mood + 100) / 2}%` }} />
          </div>
          <div className="kf-mood-scale">
            <span>Toxic</span>
            <span>Electric</span>
          </div>
          <p className="muted small">Results, signings and what you post move it. A toxic or electric crowd shows up at home matches.</p>
        </div>
        {v.trending.length > 0 && (
          <div className="kf-card kf-trending">
            <h4>Trending</h4>
            {v.trending.map((t) => (
              <button
                key={t.tag}
                type="button"
                className={`kf-trend kf-trend-btn ${query.toLowerCase() === t.tag.toLowerCase() ? "active" : ""}`}
                onClick={() => filterBy(query.toLowerCase() === t.tag.toLowerCase() ? "" : t.tag)}
              >
                <div className="kf-trend-tag">{t.tag}</div>
                <div className="muted small">{t.posts} posts</div>
              </button>
            ))}
          </div>
        )}
        <div className="kf-card kf-tips">
          <h4>How it works</h4>
          <ul>
            <li>Likes and comments matter: praise builds trust, public criticism costs it.</li>
            <li>Posts can hint at what a player is going through. Use “Ask staff” to read between the lines.</li>
            <li>Ignoring a player's big moment can be held against you.</li>
          </ul>
        </div>
      </div>
      </div>

      {profile && <ProfileModal a={profile} me={v.me} onClose={() => setProfile(null)} onOpen={setProfile} onNotice={say} />}
      {settings && (
        <SettingsModal
          s={v.settings}
          onClose={() => setSettings(false)}
          onSave={(s) =>
            kickfeedApi
              .settings(s)
              .then(() => load())
              .catch((e) => say(String(e)))
          }
        />
      )}
    </div>
  );
}
