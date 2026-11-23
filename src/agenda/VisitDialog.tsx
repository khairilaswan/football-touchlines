import { useEffect, useMemo, useState } from "react";
import Modal from "../ui/Modal";
import { agendaApi } from "./api";
import type { Destination } from "./types";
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

/** Go and see another club: now, or booked for a later day. */
export default function VisitDialog({ onClose, onGo, onBook }: { onClose: () => void; onGo: (club: number) => void; onBook: (club: number) => void }) {
  const list = useDestinations();
  const [picked, setPicked] = useState<Destination | null>(null);
  return (
    <Modal
      title="Visit another club"
      onClose={onClose}
      footer={
        <>
          <button className="secondary" onClick={onClose}>
            Cancel
          </button>
          <button className="secondary" disabled={!picked} onClick={() => picked && onBook(picked.club_id)} data-tip="Book the trip for a later day. Far trips are travelled to the night before.">
            Book a day…
          </button>
          <button disabled={!picked} onClick={() => picked && onGo(picked.club_id)}>
            Go now
          </button>
        </>
      }
    >
      <p className="small muted">The farther away, the longer it takes. You meet their owner and manager at their ground.</p>
      <DestinationList list={list} picked={picked?.club_id ?? null} onPick={setPicked} />
    </Modal>
  );
}
