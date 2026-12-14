import { useEffect, useMemo, useState } from "react";
import { niceDate } from "../api";
import Modal from "../ui/Modal";
import Tabs from "../ui/Tabs";
import { agendaApi } from "./api";
import type { Destination, ScoutMatch } from "./types";
import { MODE_WORD, duration } from "./types";

/** Clubs to visit, nearest first, with the journey from where you are. */
export function useDestinations() {
  const [list, setList] = useState<Destination[]>([]);
  useEffect(() => {
    agendaApi
      .destinations()
      .then(setList)
      .catch(() => setList([]));
  }, []);
  return list;
}

export function DestinationList({ list, picked, onPick }: { list: Destination[]; picked: number | null; onPick: (d: Destination) => void }) {
  const [filter, setFilter] = useState("");
  const shown = useMemo(() => {
    const f = filter.trim().toLowerCase();
    return (f ? list.filter((d) => d.name.toLowerCase().includes(f) || d.town.toLowerCase().includes(f)) : list).slice(0, 80);
  }, [list, filter]);
  return (
    <>
      <input placeholder="Filter by club or town" value={filter} onChange={(e) => setFilter(e.target.value)} />
      <div className="travel-list">
        {shown.map((d) => (
          <button key={d.club_id} className={`travel-row ${picked === d.club_id ? "active" : ""}`} onClick={() => onPick(d)}>
            <span>
              <strong>{d.name}</strong> <span className="small muted">{d.town}</span>
            </span>
            <span className="small muted">
              {duration(d.minutes)} {MODE_WORD[d.mode]}
              {d.km > 0 && ` · ${d.km} km`}
            </span>
          </button>
        ))}
        {shown.length === 0 && <p className="small muted">No club matches.</p>}
      </div>
    </>
  );
}

/** Go and see another club or scout a live match in the stands. */
export default function VisitDialog({
  onClose,
  onGo,
  onBook,
}: {
  onClose: () => void;
  onGo: (club: number, meta?: { name: string; minutes: number; town: string }) => void;
  onBook: (club: number, date?: string) => void;
}) {
  const list = useDestinations();
  const [matches, setMatches] = useState<ScoutMatch[]>([]);
  const [mode, setMode] = useState<"scout" | "club">("scout");
  const [pickedClub, setPickedClub] = useState<Destination | null>(null);
  const [pickedMatch, setPickedMatch] = useState<ScoutMatch | null>(null);
  const [matchFilter, setMatchFilter] = useState("");

  useEffect(() => {
    agendaApi
      .scoutMatches()
      .then((m) => {
        setMatches(m);
        if (m.length === 0) setMode("club");
      })
      .catch(() => {
        setMatches([]);
        setMode("club");
      });
  }, []);

  const shownMatches = useMemo(() => {
    const f = matchFilter.trim().toLowerCase();
    return f
      ? matches.filter(
          (m) =>
            m.home_name.toLowerCase().includes(f) ||
            m.away_name.toLowerCase().includes(f) ||
            m.town.toLowerCase().includes(f) ||
            m.tags.some((t) => t.toLowerCase().includes(f)),
        )
      : matches;
  }, [matches, matchFilter]);

  const canGoNow = mode === "scout" ? !!pickedMatch?.today : !!pickedClub;
  const canBook = mode === "scout" ? !!pickedMatch : !!pickedClub;

  return (
    <Modal
      title="Visit another club or scout a match"
      onClose={onClose}
      footer={
        <>
          <button className="secondary" onClick={onClose}>
            Cancel
          </button>
          <button
            className="secondary"
            disabled={!canBook}
            onClick={() => {
              if (mode === "scout" && pickedMatch) onBook(pickedMatch.home_id, pickedMatch.date);
              else if (mode === "club" && pickedClub) onBook(pickedClub.club_id);
            }}
            data-tip="Book the trip into your diary. Far trips are travelled to the night before."
          >
            {mode === "scout" && pickedMatch && !pickedMatch.today ? `Book for ${niceDate(pickedMatch.date, false)}…` : "Book a day…"}
          </button>
          <button
            disabled={!canGoNow}
            onClick={() => {
              if (mode === "scout" && pickedMatch) {
                onGo(pickedMatch.home_id, { name: pickedMatch.home_name, minutes: pickedMatch.minutes, town: pickedMatch.town });
              } else if (mode === "club" && pickedClub) {
                onGo(pickedClub.club_id, { name: pickedClub.name, minutes: pickedClub.minutes, town: pickedClub.town });
              }
            }}
            data-tip={mode === "scout" && pickedMatch && !pickedMatch.today ? "This match is on a later day — book it into your diary instead." : undefined}
          >
            Go now
          </button>
        </>
      }
    >
      <Tabs<"scout" | "club">
        tabs={[
          ["scout", "Scout a live match", matches.length || undefined, "Watch another match from the stands to gain scouting knowledge & tactical notes"],
          ["club", "Visit a club", undefined, "Travel to any club's ground to meet their owner and manager"],
        ]}
        value={mode}
        onChange={setMode}
      />

      {mode === "scout" ? (
        <div className="scout-dialog-body">
          <p className="small muted">
            Travel to another ground on matchday to watch targets, loanees or your next opponent in person. Once there, click <strong>Watch match from the stands</strong>.
          </p>
          <input placeholder="Filter by club, town or tag (e.g. Next opponent, Shortlist)" value={matchFilter} onChange={(e) => setMatchFilter(e.target.value)} />
          <div className="travel-list">
            {shownMatches.map((m) => (
              <button
                key={m.fixture_id}
                className={`travel-row scout-match-row ${pickedMatch?.fixture_id === m.fixture_id ? "active" : ""}`}
                onClick={() => setPickedMatch(m)}
              >
                <span className="scout-match-main">
                  <strong>
                    {m.home_name} vs {m.away_name}
                  </strong>
                  <span className="small muted">
                    {niceDate(m.date, false)} · KO {m.kickoff} · {m.competition} · {m.town}
                  </span>
                  {m.tags.length > 0 && (
                    <span className="scout-tags">
                      {m.tags.map((t) => (
                        <span key={t} className={`tag ${t === "Today" ? "good" : "event-tag"}`}>
                          {t}
                        </span>
                      ))}
                    </span>
                  )}
                </span>
                <span className="small muted">
                  {duration(m.minutes)} {MODE_WORD[m.mode]}
                  {m.km > 0 && ` · ${m.km} km`}
                </span>
              </button>
            ))}
            {shownMatches.length === 0 && <p className="small muted">No upcoming matches found in the next 7 days.</p>}
          </div>
        </div>
      ) : (
        <div className="scout-dialog-body">
          <p className="small muted">The farther away, the longer it takes. You meet their owner and manager at their ground.</p>
          <DestinationList list={list} picked={pickedClub?.club_id ?? null} onPick={setPickedClub} />
        </div>
      )}
    </Modal>
  );
}
