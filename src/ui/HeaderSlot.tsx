import { createContext, ReactNode, useContext } from "react";
import { createPortal } from "react-dom";

/**
 * The strip under the screen title in the game header (the FM-style sub-tabs).
 * A screen puts its main tabs there with `<Tabs header ...>`; outside the
 * career shell (dialogs, the world viewer) they stay where they are.
 */
const Slot = createContext<HTMLElement | null>(null);

export const HeaderSlotProvider = Slot.Provider;

/** Renders the children in the header strip when there is one, otherwise in place. */
export function InHeader({ children }: { children: ReactNode }) {
  const slot = useContext(Slot);
  return slot ? createPortal(children, slot) : <>{children}</>;
}
