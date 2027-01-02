import { useCallback, useEffect, useState } from "react";
import type { Seated } from "../../office/visitors";
import type { Quality } from "../../screens/career/live/three/quality";
import { useSpeakers, type Speakers } from "../../talk/press3d/useSpeakers";
import type { Turn, Who } from "../../types";
import type { Dining } from "../types";
import { keyOf } from "./dining";
import RestaurantScene from "./RestaurantScene";
import type { RestaurantRoom, Spot } from "./room";

/** A talk in the restaurant: across the player's own table, or beside the table of somebody they walked over to. */
export default function RestaurantTalk({
  dining,
  people,
  busy,
  quality,
  onLost,
  onSlow,
  ...words
}: {
  dining: Dining;
  /** Number of the conversation. */
  talk: number;
  people: Seated[];
  turns: Turn[];
  /** Who said each line. */
  speakers: (Who | null)[];
  /** What the manager is saying, until the game has taken it in. */
  saying: string | null;
  /** An answer is on its way. */
  busy: boolean;
  /** A voice reads the lines. */
  aloud: boolean;
  quality: Quality;
  onLost: () => void;
  onSlow: () => void;
}) {
  const [room, setRoom] = useState<RestaurantRoom>(),
    [guests, setGuests] = useState<Speakers>();
  const keys = people.map((p) => keyOf(p.who)),
    who = keys.join();
  useEffect(() => {
    const at = who.split(",");
    setGuests(
      room && {
        feel: (moods) => moods.forEach((mood, i) => room.feel(at[i], mood ?? -1)),
        react: (i, kind, after, strength) => room.react(at[i], kind, after, strength),
        speak: (i, seconds) => room.speak(at[i], seconds),
        hush: room.hush,
      },
    );
  }, [room, who]);
  useEffect(() => room?.thinking(busy), [room, busy]);
  const speaker = useSpeakers(guests, { people, ...words });
  const mine = dining.people.some((p) => p.mine && keyOf(p.who) === keys[0]),
    spot: Spot = mine ? "table" : { key: keys[0] };
  const names = people.map((p) => p.name).join(", ");
  return (
    <RestaurantScene
      dining={dining}
      quality={quality}
      spot={spot}
      course="drink"
      named={people.map((p) => p.who)}
      speaker={speaker === null ? undefined : people[speaker]?.who}
      warmth={useCallback((w: Who) => people.find((p) => keyOf(p.who) === keyOf(w))?.warmth ?? 0.4, [people])}
      label={mine ? `Your table at ${dining.name}. Across from you: ${names}.` : `You stand beside a table at ${dining.name}. At the table: ${names}.`}
      loading={mine ? "You sit down at your table…" : "You walk over to the table…"}
      onView={setRoom}
      onLost={onLost}
      onSlow={onSlow}
    />
  );
}
