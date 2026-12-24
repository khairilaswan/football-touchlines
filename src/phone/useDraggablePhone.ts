import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, PointerEvent as ReactPointerEvent, RefObject } from "react";
import {
  clampPhoneFabPosition,
  hasExceededPhoneDragThreshold,
  loadStoredPhoneFabPosition,
  saveStoredPhoneFabPosition,
  type PhoneFabPoint,
} from "./phonePosition";

interface DragSession {
  pointerId: number;
  startPointer: PhoneFabPoint;
  startPos: PhoneFabPoint;
  elWidth: number;
  elHeight: number;
  moved: boolean;
}

export interface DraggablePhoneBinding {
  ref: RefObject<HTMLButtonElement>;
  isFloating: boolean;
  isDragging: boolean;
  position: PhoneFabPoint | null;
  style: CSSProperties | undefined;
  onPointerDown: (e: ReactPointerEvent<HTMLButtonElement>) => void;
  onPointerMove: (e: ReactPointerEvent<HTMLButtonElement>) => void;
  onPointerUp: (e: ReactPointerEvent<HTMLButtonElement>) => void;
  onPointerCancel: (e: ReactPointerEvent<HTMLButtonElement>) => void;
  /** Returns true if a click immediately following a drag should be suppressed. */
  consumeSuppressedClick: () => boolean;
}

const DEFAULT_FALLBACK_SIZE = { width: 120, height: 42 };

function getActiveCssZoom(): number {
  if (typeof document === "undefined") return 1;
  const root = document.documentElement;
  if (root.dataset.uiZoomEngine !== "css") return 1;
  const raw = parseFloat(root.style.zoom || root.style.getPropertyValue("--ui-zoom") || "1");
  return Number.isFinite(raw) && raw > 0.25 && raw < 4 ? raw : 1;
}

function getLogicalViewport(): { width: number; height: number } {
  const zoom = getActiveCssZoom();
  return {
    width: window.innerWidth / zoom,
    height: window.innerHeight / zoom,
  };
}

/**
 * Makes the floating Phone button freely draggable anywhere in the viewport,
 * clamped to safe screen edges, persisted across reloads, while keeping normal
 * clicks intact to open the Phone.
 */
export function useDraggablePhone(): DraggablePhoneBinding {
  const ref = useRef<HTMLButtonElement>(null);
  const [position, setPosition] = useState<PhoneFabPoint | null>(() => {
    const saved = loadStoredPhoneFabPosition();
    if (!saved || typeof window === "undefined") return saved;
    return clampPhoneFabPosition(saved, DEFAULT_FALLBACK_SIZE, getLogicalViewport());
  });
  const [isDragging, setIsDragging] = useState(false);

  const dragRef = useRef<DragSession | null>(null);
  const suppressClickRef = useRef(false);
  const posRef = useRef<PhoneFabPoint | null>(position);
  posRef.current = position;

  // Re-clamp on mount (once actual button dimensions are known) and on viewport resize.
  useEffect(() => {
    const reclamp = () => {
      const cur = posRef.current;
      if (!cur) return;
      const zoom = getActiveCssZoom();
      const rect = ref.current?.getBoundingClientRect();
      const size =
        rect && rect.width > 0 && rect.height > 0
          ? { width: rect.width / zoom, height: rect.height / zoom }
          : DEFAULT_FALLBACK_SIZE;
      const clamped = clampPhoneFabPosition(cur, size, getLogicalViewport());
      if (clamped.x !== cur.x || clamped.y !== cur.y) {
        setPosition(clamped);
        saveStoredPhoneFabPosition(clamped);
      }
    };

    reclamp();
    window.addEventListener("resize", reclamp);
    return () => window.removeEventListener("resize", reclamp);
  }, []);

  const onPointerDown = useCallback((e: ReactPointerEvent<HTMLButtonElement>) => {
    // Only primary mouse button or touch/pen
    if (e.pointerType === "mouse" && e.button !== 0) return;
    const el = e.currentTarget;
    const zoom = getActiveCssZoom();
    const rect = el.getBoundingClientRect();
    dragRef.current = {
      pointerId: e.pointerId,
      startPointer: { x: e.clientX, y: e.clientY },
      startPos: { x: rect.left / zoom, y: rect.top / zoom },
      elWidth: (rect.width || DEFAULT_FALLBACK_SIZE.width) / zoom,
      elHeight: (rect.height || DEFAULT_FALLBACK_SIZE.height) / zoom,
      moved: false,
    };
    suppressClickRef.current = false;
    try {
      el.setPointerCapture(e.pointerId);
    } catch {
      // Synthetic pointer events in tests may not support capture
    }
  }, []);

  const onPointerMove = useCallback((e: ReactPointerEvent<HTMLButtonElement>) => {
    const session = dragRef.current;
    if (!session || session.pointerId !== e.pointerId) return;

    const currentPointer = { x: e.clientX, y: e.clientY };
    if (!session.moved && !hasExceededPhoneDragThreshold(session.startPointer, currentPointer)) {
      return;
    }

    if (!session.moved) {
      session.moved = true;
      setIsDragging(true);
    }

    const zoom = getActiveCssZoom();
    const nextRaw = {
      x: session.startPos.x + (currentPointer.x - session.startPointer.x) / zoom,
      y: session.startPos.y + (currentPointer.y - session.startPointer.y) / zoom,
    };
    const clamped = clampPhoneFabPosition(
      nextRaw,
      { width: session.elWidth, height: session.elHeight },
      getLogicalViewport(),
    );
    posRef.current = clamped;
    setPosition(clamped);
  }, []);

  const finishDrag = useCallback((e: ReactPointerEvent<HTMLButtonElement>, cancelled: boolean) => {
    const session = dragRef.current;
    if (!session || session.pointerId !== e.pointerId) return;
    dragRef.current = null;
    try {
      if (e.currentTarget.hasPointerCapture?.(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      // Ignore capture release errors
    }
    if (session.moved) {
      suppressClickRef.current = true;
      setIsDragging(false);
      if (!cancelled && posRef.current) {
        saveStoredPhoneFabPosition(posRef.current);
      }
      // Clear suppression on next tick in case synthetic pointerup doesn't fire click
      window.setTimeout(() => {
        suppressClickRef.current = false;
      }, 60);
    }
  }, []);

  const onPointerUp = useCallback(
    (e: ReactPointerEvent<HTMLButtonElement>) => finishDrag(e, false),
    [finishDrag],
  );

  const onPointerCancel = useCallback(
    (e: ReactPointerEvent<HTMLButtonElement>) => finishDrag(e, true),
    [finishDrag],
  );

  const consumeSuppressedClick = useCallback(() => {
    if (suppressClickRef.current) {
      suppressClickRef.current = false;
      return true;
    }
    return false;
  }, []);

  const style: CSSProperties | undefined = position
    ? {
        position: "fixed",
        left: `${position.x}px`,
        top: `${position.y}px`,
        right: "auto",
        bottom: "auto",
        zIndex: 655,
      }
    : undefined;

  return {
    ref,
    isFloating: position !== null,
    isDragging,
    position,
    style,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onPointerCancel,
    consumeSuppressedClick,
  };
}
