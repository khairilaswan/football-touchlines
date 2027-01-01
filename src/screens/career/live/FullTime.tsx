import { ReactNode, useEffect, useState } from "react";
import { api } from "../../../api";
import type { Id, LiveSnapshot, MatchEvent, MicroEncounter, TalkView } from "../../../types";
import Modal from "../../../ui/Modal";
import Tabs from "../../../ui/Tabs";
import ChatDialog from "../ChatDialog";
import { eventMinute } from "../MatchScreen";
import TeamTalk, { type TalkRoomScene, type Talks } from "./TeamTalk";
import Whistle, { type WhistleLog } from "./Whistle";

type Tab = "summary" | "players" | "whistle" | "talk";

/** Colour for a match rating, from poor (red) to outstanding (green). */
function ratingColour(r: number) {
  if (r >= 8) return "#2e9e5b";
  if (r >= 7.2) return "#5fae4e";
  if (r >= 6.6) return "#b6a33a";
  if (r >= 6) return "#d07d32";
  return "#c94a3f";
}

/**
 * The full-time report: the score and who scored, the match in numbers,
 * every player's rating, the player of the match, and the post-match team
 * talk for the manager.
 */
export default function FullTime({
  home,
  away,
  score,
  snapshot,
  events,
  side,
  controls,
  name,
  person,
  stats,
  talks,
  onTalk,
  whistle,
  onWhistle,
  onSnapshot,
  talkScene,
  onContinue,
  finishing,
  onClose,
  initialTunnel,
}: {
  home: string;
  away: string;
  score: [number, number];
  snapshot: LiveSnapshot;
  events: MatchEvent[];
  side: number;
  controls: boolean;
  name: (id: Id) => string;
  /** A clickable player name. */
  person: (id: Id) => ReactNode;
  /** The stat bars for the match. */
  stats: ReactNode;
  talks: Talks;
  onTalk: (t: Talks) => void;
  whistle: WhistleLog;
  onWhistle: (l: WhistleLog) => void;
  onSnapshot: (s: LiveSnapshot) => void;
  /** For the team talk in the 3D dressing room. */
  talkScene?: TalkRoomScene;
  onContinue: () => void;
  finishing: boolean;
  onClose: () => void;
  /** People in the tunnel, for the browser preview. Without it, the game says who waits there. */
  initialTunnel?: MicroEncounter[];
}) {
  const [tab, setTab] = useState<Tab>("summary");
  const [tunnel, setTunnel] = useState<MicroEncounter[]>(initialTunnel ?? []);
  const [tunnelChat, setTunnelChat] = useState<TalkView | null>(null);
  const [doneTunnel, setDoneTunnel] = useState<string[]>([]);
  const played = snapshot.players.filter((p) => p.minutes > 0);
  const minePlayed = played.filter((p) => p.team === side);
  const motm = [...played].sort((a, b) => b.rating - a.rating)[0];
  const myTop = [...minePlayed].sort((a, b) => b.rating - a.rating)[0];
  const myLow = [...minePlayed].sort((a, b) => a.rating - b.rating)[0];
  const mySubbed = minePlayed.find((p) => !p.on_pitch && p.minutes > 0);
  const goals = events.filter((e) => e.kind.type === "goal");
  const moments = events.filter(
    (e) =>
      ["goal", "red", "penalties"].includes(e.kind.type) ||
      (e.kind.type === "shot" && e.kind.xg >= 0.3),
  );
  const bigChances = [0, 1].map(
    (t) =>
      events.filter(
        (e) => e.team === t && e.kind.type === "shot" && e.kind.xg >= 0.25,
      ).length,
  );
  const pens = events.find((e) => e.kind.type === "penalties");
  const mine = score[side] - score[1 - side];
  const verdict = mine > 0 ? "Win" : mine < 0 ? "Defeat" : "Draw";

  useEffect(() => {
    if (!controls || initialTunnel) return;
    api
      .talkMicroEncounters({
        top_player: myTop?.id ?? null,
        low_player: myLow?.id ?? null,
        subbed_player: mySubbed?.id ?? null,
        won: mine > 0,
        lost: mine < 0,
      })
      .then(setTunnel)
      .catch(() => setTunnel([]));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [controls]);

  const openTunnelEncounter = async (enc: MicroEncounter) => {
    try {
      const started = await api.talkStartMicro(enc);
      setTunnelChat(started);
      setDoneTunnel((prev) => (prev.includes(enc.id) ? prev : [...prev, enc.id]));
    } catch {
      /* ignore */
    }
  };
  const scorers = (t: number) =>
    goals
      .filter((e) => e.team === t)
      .map((e, i) =>
        e.kind.type === "goal" ? (
          <li key={i}>
            ⚽ {person(e.kind.scorer)}{" "}
            <span className="muted">{eventMinute(e)}</span>
            {e.kind.penalty ? " (pen)" : ""}
            {e.kind.own_goal ? " (og)" : ""}
          </li>
        ) : null,
      );

  return (
    <Modal
      title={undefined}
      onClose={onClose}
      size="huge"
      className="fulltime"
      footer={
        <>
          <button className="secondary" onClick={onClose}>
            Back to the pitch
          </button>
          <button onClick={onContinue} disabled={finishing}>
            {finishing ? "Saving…" : "Continue"}
          </button>
        </>
      }
    >
      <header className="ft-head">
        <div className="ft-team">
          <strong>{home}</strong>
          <ul>{scorers(0)}</ul>
        </div>
        <div className="ft-score">
          <span className="muted small">
            Full time{controls ? ` · ${verdict}` : ""}
          </span>
          <span className="ft-big">
            {score[0]} – {score[1]}
          </span>
          {pens && pens.kind.type === "penalties" && (
            <span className="small">
              {pens.kind.home}–{pens.kind.away} on penalties
            </span>
          )}
          <span className="muted small">
            xG {snapshot.stats[0].xg.toFixed(2)} –{" "}
            {snapshot.stats[1].xg.toFixed(2)}
          </span>
        </div>
        <div className="ft-team r">
          <strong>{away}</strong>
          <ul>{scorers(1)}</ul>
        </div>
      </header>
      <Tabs
        value={tab}
        onChange={setTab}
        tabs={[
          ["summary", "Summary"],
          ["players", "Player ratings"],
          ...(controls
            ? [
                [
                  "whistle",
                  "At the whistle",
                  whistle.length ? "✓" : undefined,
                  "Thank the crowd, refuse a handshake, have a word with their manager or the officials...",
                ] as [Tab, string, string?, string?],
                [
                  "talk",
                  "Team talk",
                  talks.team ? "✓" : undefined,
                  "Talk to your players before they go home",
                ] as [Tab, string, string?, string?],
              ]
            : []),
        ]}
      />
      {tab === "summary" && (
        <div className="ft-summary">
          <section>
            <h3>The match in numbers</h3>
            {stats}
            <div className="stat-bars">
              <div
                className="stat-bar"
                data-tip="Shots worth at least a quarter of a goal"
              >
                <span className="lbl">Big chances</span>
                <span>{bigChances[0]}</span>
                <span className="twin">
                  <span
                    style={{
                      width: `${(100 * bigChances[0]) / (bigChances[0] + bigChances[1] || 1)}%`,
                    }}
                  />
                  <span
                    style={{
                      width: `${(100 * bigChances[1]) / (bigChances[0] + bigChances[1] || 1)}%`,
                    }}
                  />
                </span>
                <span className="r">{bigChances[1]}</span>
              </div>
            </div>
          </section>
          <section>
            {motm && (
              <div className="ft-motm">
                <span className="muted small">Player of the match</span>
                <strong>{person(motm.id)}</strong>
                <span className="small">
                  {motm.team === 0 ? home : away} · {motm.position}
                  {motm.goals > 0
                    ? ` · ${motm.goals} goal${motm.goals > 1 ? "s" : ""}`
                    : ""}
                  {motm.assists > 0
                    ? ` · ${motm.assists} assist${motm.assists > 1 ? "s" : ""}`
                    : ""}
                </span>
                <span
                  className="ft-rating"
                  style={{ background: ratingColour(motm.rating) }}
                >
                  {motm.rating.toFixed(1)}
                </span>
              </div>
            )}
            <h3>Key moments</h3>
            <ul className="ft-moments">
              {moments.length === 0 && (
                <li className="muted small">A quiet one.</li>
              )}
              {moments.map((e, i) => {
                const k = e.kind;
                const team = e.team === 0 ? home : away;
                return (
                  <li key={i}>
                    <span className="muted minute">
                      {k.type === "penalties" ? "" : eventMinute(e)}
                    </span>
                    <span>
                      {k.type === "goal" && (
                        <>
                          ⚽ <strong>Goal</strong> {person(k.scorer)} ({team})
                          {k.assist !== null && (
                            <span className="muted">
                              {" "}
                              · assist {name(k.assist)}
                            </span>
                          )}
                        </>
                      )}
                      {k.type === "red" && (
                        <>
                          <span className="card-r" /> Sent off:{" "}
                          {person(k.player)} ({team})
                        </>
                      )}
                      {k.type === "shot" && (
                        <span className="muted">
                          Big chance for {person(k.player)} ({team})
                          {k.on_target ? ", saved" : ", missed"}
                        </span>
                      )}
                      {k.type === "penalties" && (
                        <>
                          Penalties: {k.home}–{k.away}
                        </>
                      )}
                    </span>
                  </li>
                );
              })}
            </ul>
            {controls && tunnel.length > 0 && (
              <div className="ft-tunnel">
                <h3>In the tunnel</h3>
                <div className="micro-grid">
                  {tunnel.map((enc) => (
                    <button
                      key={enc.id}
                      type="button"
                      className={`micro-card ${doneTunnel.includes(enc.id) ? "done" : ""}`}
                      onClick={() => openTunnelEncounter(enc)}
                    >
                      <span className="tag">{doneTunnel.includes(enc.id) ? "✓ Spoken" : enc.setting}</span>
                      <strong>{enc.title}</strong>
                      <span className="small muted">{enc.teaser}</span>
                    </button>
                  ))}
                </div>
              </div>
            )}
          </section>
        </div>
      )}
      {tunnelChat && (
        <ChatDialog
          kind={tunnelChat.kind}
          resumeId={tunnelChat.id}
          initialView={tunnelChat}
          onClose={() => setTunnelChat(null)}
        />
      )}
      {tab === "players" && (
        <div className="ft-players">
          {[0, 1].map((t) => (
            <section key={t}>
              <h3>{t === 0 ? home : away}</h3>
              <table className="ratings">
                <thead>
                  <tr>
                    <th />
                    <th>Player</th>
                    <th className="num">Min</th>
                    <th className="num">G</th>
                    <th className="num">A</th>
                    <th className="num">Rating</th>
                  </tr>
                </thead>
                <tbody>
                  {played
                    .filter((p) => p.team === t)
                    .sort((a, b) => b.rating - a.rating)
                    .map((p) => (
                      <tr key={p.id}>
                        <td>
                          <span className={`pos pos-${p.position}`}>
                            {p.position}
                          </span>
                        </td>
                        <td>
                          {person(p.id)}
                          {p.yellow > 0 && <span className="card-y" />}
                          {p.red && <span className="card-r" />}
                          {p.injured && (
                            <span className="negative small"> injured</span>
                          )}
                          {motm && p.id === motm.id && (
                            <span
                              className="ft-star"
                              data-tip="Player of the match"
                            >
                              {" "}
                              ★
                            </span>
                          )}
                        </td>
                        <td className="num muted">{p.minutes}</td>
                        <td className="num">{p.goals || ""}</td>
                        <td className="num">{p.assists || ""}</td>
                        <td className="num">
                          <span
                            className="ft-rating"
                            style={{ background: ratingColour(p.rating) }}
                          >
                            {p.rating.toFixed(1)}
                          </span>
                        </td>
                      </tr>
                    ))}
                </tbody>
              </table>
            </section>
          ))}
        </div>
      )}
      {tab === "whistle" && controls && (
        <Whistle log={whistle} onLog={onWhistle} />
      )}
      {tab === "talk" && controls && (
        <TeamTalk
          phase="full_time"
          side={side}
          snapshot={snapshot}
          players={played.filter((p) => p.team === side)}
          name={name}
          talks={talks}
          onTalk={onTalk}
          onSnapshot={onSnapshot}
          scene={talkScene}
        />
      )}
    </Modal>
  );
}
