import { CSSProperties, ReactNode, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { isTopBackdrop, nextModalZ } from "./modalStack";

/** A dialog over the screen; Escape or the backdrop closes it. */
export default function Modal({
  title,
  onClose,
  children,
  size,
  footer,
  style,
  className,
  expandable,
  expanded: controlledExpanded,
  onExpandedChange,
}: {
  style?: CSSProperties;
  title?: ReactNode;
  onClose: () => void;
  children: ReactNode;
  size?: "wide" | "huge" | "profile";
  footer?: ReactNode;
  /** Extra class on the dialog box. */
  className?: string;
  /** Show an expand/restore button (defaults to true for wide/huge/profile/chat modals). */
  expandable?: boolean;
  /** Optional controlled expanded state. */
  expanded?: boolean;
  /** Optional callback fired whenever expanded state toggles. */
  onExpandedChange?: (expanded: boolean) => void;
}) {
  const backdrop = useRef<HTMLDivElement>(null);
  const [zIndex] = useState(() => nextModalZ());
  const [internalExpanded, setInternalExpanded] = useState(false);
  const expanded = controlledExpanded ?? internalExpanded;
  const toggleExpanded = () => {
    const next = !expanded;
    if (controlledExpanded === undefined) setInternalExpanded(next);
    onExpandedChange?.(next);
  };
  const canExpand =
    expandable ??
    (size === "profile" ||
      size === "wide" ||
      size === "huge" ||
      (className?.includes("chat") ?? false));
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (isTopBackdrop(backdrop.current)) onClose();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  return createPortal(
    <div ref={backdrop} className="modal-backdrop" style={{ zIndex }} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div
        className={`modal ${size ?? ""} ${className ?? ""} ${expanded ? "expanded" : ""}`}
        style={style}
        role="dialog"
        aria-label={typeof title === "string" ? title : undefined}
      >
        {title && <h2>{title}</h2>}
        <div className="modal-controls">
          {canExpand && (
            <button
              type="button"
              className="modal-ctrl modal-expand"
              aria-label={expanded ? "Restore window size" : "Expand window"}
              title={expanded ? "Restore window size" : "Expand window"}
              onClick={toggleExpanded}
            >
              {expanded ? (
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M6 2v4H2M10 14v-4h4M2 6l4-4M14 10l-4 4" />
                </svg>
              ) : (
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M10 2h4v4M6 14H2v-4M14 2l-4.5 4.5M2 14l4.5-4.5" />
                </svg>
              )}
            </button>
          )}
          <button type="button" className="modal-ctrl close" aria-label="Close" title="Close" onClick={onClose}>
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" aria-hidden="true">
              <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" />
            </svg>
          </button>
        </div>
        {children}
        {footer && <div className="row end">{footer}</div>}
      </div>
    </div>,
    document.body,
  );
}
