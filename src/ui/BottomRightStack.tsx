import type { ReactNode } from "react";
import "./bottom-right-stack.css";

interface BottomRightStackProps {
  children: ReactNode;
  /** True when the slide-up Phone drawer is open so remaining toasts slide left of it. */
  phoneOpen?: boolean;
  /** Use lower bottom offset (18px) when no AssistantDock footer bar is mounted. */
  compactBottom?: boolean;
}

/**
 * Single unified bottom-right flex stack for all floating notifications
 * (step notes, tour card, VIP arrivals, incoming calls) and the Phone dock pill.
 */
export default function BottomRightStack({
  children,
  phoneOpen = false,
  compactBottom = false,
}: BottomRightStackProps) {
  return (
    <div
      className={`br-notif-stack${phoneOpen ? " is-phone-open" : ""}${compactBottom ? " is-compact-bottom" : ""}`}
      data-testid="bottom-right-stack"
    >
      {children}
    </div>
  );
}
