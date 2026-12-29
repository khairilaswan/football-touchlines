import { useEffect, useState } from "react";
import type { Stadium } from "../../types";

/** Before a club gives up its custom 3D ground. */
export function Farewell({ name }: { name: string }) {
  return (
    <p role="status" className="studio-farewell">
      <strong>{name} will lose its custom 3D model.</strong> The model can't show changed stands. When the work is finished, the estate and
      the 3D matches show a standard ground with your stands instead. This can't be undone.
    </p>
  );
}

/** The same warning for works on the stadium as a whole, if the ground has a model of its own. */
export function FarewellIfCustom({ stadium }: { stadium: Stadium }) {
  const [custom, setCustom] = useState(false);
  useEffect(() => {
    const away = new AbortController();
    import("../../screens/career/live/three/stadiumModel")
      .then(({ findStadium, lookUp }) => findStadium(lookUp(stadium), stadium.pitch_length_m, stadium.pitch_width_m, away.signal))
      .then((found) => {
        if (!away.signal.aborted) setCustom(!!found);
      })
      .catch(() => {});
    return () => away.abort();
  }, [stadium]);
  return custom ? <Farewell name={stadium.name} /> : null;
}
