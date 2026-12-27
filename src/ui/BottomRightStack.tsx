import type { ReactNode } from "react";
import "./bottom-right-stack.css";

interface BottomRightStackProps {
  children: ReactNode;
  /** True when the slide-up Phone drawer is open so remaining toasts slide left of it. */
  phoneOpen?: boolean;
  /** Use lower bottom offset (18px) when no AssistantDock footer bar is mounted. */
  compactBottom?: boolean;
  /** Extra right offset in px (e.g. when AssistantDock is docked on the right side). */
  rightOffset?: number;
}

/**
 * Single unified bottom-right flex stack for all floating notifications
 * (step notes, tour card, VIP arrivals, incoming calls) and the Phone dock pill.
 */
export default function BottomRightStack({
  children,
  phoneOpen = false,
  compactBottom = false,
  rightOffset = 0,
}: BottomRightStackProps) {
  return (
    <div
      className={`br-notif-stack${phoneOpen ? " is-phone-open" : ""}${compactBottom ? " is-compact-bottom" : ""}`}
      style={rightOffset > 0 ? ({ "--br-right-offset": `${rightOffset}px` } as React.CSSProperties) : undefined}
      data-testid="bottom-right-stack"
    >
      {children}
    </div>
  );
}
