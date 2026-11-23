import { useCallback, useEffect, useState } from "react";
import Modal from "../ui/Modal";
import { useGameNav } from "../ui/GameNav";
import { kickfeedApi } from "./api";
import Avatar, { fmtCount, Verified } from "./Avatar";
import PostCard from "./PostCard";
import type { Author, AuthorView, ProfileView } from "./types";
import "./kickfeed.css";

/**
 * Standalone Kickfeed account dialog that can be opened from anywhere in the
 * game (e.g. right-clicking any player or club name -> "Show Kickfeed Account").
 */
export default function KickfeedAuthorDialog({
  author,
  onClose,
}: {
  author: Author;
  onClose: () => void;
}) {
  const [target, setTarget] = useState<Author>(author);
  const [profile, setProfile] = useState<ProfileView | null>(null);
  const [me, setMe] = useState<AuthorView | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const nav = useGameNav();

  useEffect(() => {
    setTarget(author);
  }, [author]);

  const load = useCallback(() => {
    setErr(null);
    kickfeedApi
      .profile(target)
      .then(setProfile)
      .catch((e) => setErr(String(e)));
  }, [target]);

  useEffect(() => {
    load();
    kickfeedApi
      .feed("for_you")
      .then((f) => setMe(f.me))
      .catch(() => {});
  }, [load]);

  const by = profile?.by;
  const banner = by?.kit
    ? { background: `linear-gradient(120deg, ${by.kit.primary}, ${by.kit.secondary})` }
    : undefined;

  const openGame = () => {
    if (!nav || !by) return;
    if (by.author.kind === "club") nav.openClub(by.author.id);
    else if (by.author.kind === "player") nav.openPlayer(by.author.id);
    else if (by.who) nav.openNpc(by.who);
    onClose();
  };

  return (
    <Modal onClose={onClose} size="wide" className="kf-profile-modal">
      <div className="kf-profile">
        {by ? (
          <>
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
              {profile?.can_follow && (
                <button
                  type="button"
                  className={profile.followed ? "secondary" : "primary"}
                  onClick={() =>
                    kickfeedApi
                      .follow(by.author, !profile.followed)
                      .then((on) => {
                        setNotice(on ? `Following ${by.name} on Kickfeed.` : `Unfollowed ${by.name}.`);
                        load();
                      })
                      .catch((e) => setErr(String(e)))
                  }
                >
                  {profile.followed ? "Following ✓" : "Follow"}
                </button>
              )}
              {nav && by.author.kind !== "fan" && by.author.kind !== "user" && (
                <button type="button" className="secondary" onClick={openGame}>
                  Open profile
                </button>
              )}
            </div>
            {notice && <p className="small muted">{notice}</p>}
            {profile && (
              <>
                <p className="kf-bio">{profile.bio}</p>
                <div className="kf-profile-stats">
                  <span>
                    <strong>{fmtCount(profile.post_count)}</strong> posts
                  </span>
                  <span>
                    <strong>{fmtCount(by.followers)}</strong> followers
                  </span>
                  <span>
                    <strong>{fmtCount(profile.following)}</strong> following
                  </span>
                </div>
                {profile.notes.length > 0 && (
                  <div className="kf-profile-notes">
                    {profile.notes.map((n, i) => (
                      <div key={i}>{n}</div>
                    ))}
                  </div>
                )}
                <div className="kf-profile-posts">
                  {profile.posts.map((x) => (
                    <PostCard
                      key={x.id}
                      post={x}
                      me={me ?? by}
                      onOpen={(a) => setTarget(a.author)}
                      onChanged={load}
                      onNotice={setNotice}
                    />
                  ))}
                  {!profile.posts.length && <p className="muted">No Kickfeed posts yet.</p>}
                </div>
              </>
            )}
          </>
        ) : err ? (
          <p className="error">{err}</p>
        ) : (
          <p className="muted">Loading Kickfeed account…</p>
        )}
      </div>
    </Modal>
  );
}
