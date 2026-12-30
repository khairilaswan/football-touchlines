import { useEffect, useState } from "react";
import type { Stadium } from "../../types";
import type { Quality } from "../../screens/career/live/three/quality";
import type { GroundModel } from "./spread";

/** The authored 3D model of a club's ground: undefined while it loads, null if there is none. The plots depend on its size. */
export function useGround(stadium: Stadium | null | undefined, quality: Quality): GroundModel | null | undefined {
  const [ground, setGround] = useState<GroundModel | null>();
  // The view brings a new object after each change of the club, mostly about the same ground.
  const key =
    stadium &&
    JSON.stringify([stadium.id, stadium.name, stadium.town, stadium.asset, stadium.source_ids, stadium.pitch_length_m, stadium.pitch_width_m, quality]);
  useEffect(() => {
    if (!stadium) {
      setGround(null);
      return;
    }
    const away = new AbortController();
    import("./authored")
      .then(({ measure }) => measure(stadium, quality, away.signal))
      .then((found) => {
        if (!away.signal.aborted) setGround(found ?? null);
      })
      .catch(() => {
        // The estate builds a ground from the stand plan instead.
        if (!away.signal.aborted) setGround(null);
      });
    return () => away.abort();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return ground;
}
