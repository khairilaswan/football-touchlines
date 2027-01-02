import { useEffect, useState } from "react";
import type { TalkView } from "../../types";
import { cityApi } from "../api";
import type { Dining } from "../types";

/** The restaurant that the player is in, when they talk to somebody in town. */
export function useDining(view: Pick<TalkView, "method" | "place"> | null | undefined): Dining | null {
  const town = view?.method === "face_to_face" && view.place === "town";
  const [dining, setDining] = useState<Dining | null>(null);
  useEffect(() => {
    if (!town) return setDining(null);
    let live = true;
    cityApi
      .dining()
      .then((d) => live && setDining(d))
      .catch((e) => console.warn("The restaurant is not known", e));
    return () => {
      live = false;
    };
  }, [town]);
  return dining;
}
