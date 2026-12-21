import { ResourceMonitor, useMatchResources } from "./ResourceMonitor";
import { useCallback, useEffect, useMemo, useRef, useState, type MutableRefObject } from "react";
import type { LiveStart, MatchEvent, PlayedMatch } from "../../../types";
import type { MatchActors, MatchFrame, Pitch } from "./matchFrame";
import type { createStadium } from "./three/stadium";
import type { ViewOptions } from "./three/overlays";
import {
  CAMERA_GROUPS,
  CAMERA_MODE_MAP,
  CAMERA_MODES,
  createCameraControlInput,
  type CameraMode,
} from "./three/cameras";
import { presets, savedQuality, type Quality } from "./three/quality";
import type { FocusedInteractable, WorldInteractable } from "./three/managerInteract";
import { ManagerInteractPanel, ManagerReticle, type ManagerInteractionBridge } from "./ManagerInteractPanel";
import "./match-view.css";

type Mode = "flat" | CameraMode;
const ALL_3D_MODES = CAMERA_MODES.map((m) => m.id);
const VALID_MODES = new Set<string>(["flat", ...ALL_3D_MODES]);
const qualityKey = "fsw.match.quality";
const preference = "fsw.match.view";

function isTypingTarget(target: EventTarget | null) {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

/** The existing canvas stays mounted as a transparent HUD, or takes back
 * the whole picture if WebGL is unavailable. Only the match owns the clock. */
export function useMatchView(
  match: LiveStart | PlayedMatch,
  pitch: Pitch | null,
  redraw: MutableRefObject<() => void>,
  expanded = false,
  managerInteraction?: ManagerInteractionBridge,
) {
  const [mode, setMode] = useState<Mode>(() => {
    const saved = localStorage.getItem(preference);
    return saved && VALID_MODES.has(saved) ? (saved as Mode) : "flat";
  });
  const [requested, setQuality] = useState<Quality>(() => savedQuality(localStorage.getItem(qualityKey), navigator.hardwareConcurrency));
  const [failed, setFailed] = useState(false);
  const [pointerLocked, setPointerLocked] = useState(false);
  const [autoLook, setAutoLook] = useState(false);
  const [povTargetLabel, setPovTargetLabel] = useState<string>("Auto · Carrier");
  const [focusedNpc, setFocusedNpc] = useState<FocusedInteractable | null>(null);
  const [activeNpc, setActiveNpc] = useState<WorldInteractable | null>(null);
  const host = useRef<HTMLDivElement>(null);
  const [engine, setEngine] = useState<Awaited<ReturnType<typeof createStadium>> | null>(null);
  const controlRef = useRef(createCameraControlInput());
  const keysRef = useRef(new Set<string>());
  const lastDrawMsRef = useRef(0);
  const bottleAnimUntilRef = useRef(0);
  const activeNpcRef = useRef<WorldInteractable | null>(null);
  activeNpcRef.current = activeNpc;
  const focusedNpcRef = useRef<FocusedInteractable | null>(null);
  focusedNpcRef.current = focusedNpc;
  const hasInteractionRef = useRef(false);
  hasInteractionRef.current = Boolean(managerInteraction && !managerInteraction.disabled);
  const enabled = mode !== "flat" && !!pitch;
  const live = !("outcome" in match);
  const { ready, plan, pressure } = useMatchResources(live ? "live" : enabled ? "replay" : null);
  const limit = pressure ? "low" : plan?.quality;
  const quality = limit && limit !== "manual" && presets[limit].detail < presets[requested].detail ? limit : requested;
  const descriptor = mode !== "flat" ? CAMERA_MODE_MAP[mode] : undefined;
  const interactiveKind = descriptor?.interactive;

  useEffect(() => {
    localStorage.setItem(preference, mode);
  }, [mode]);

  useEffect(() => {
    const el = host.current;
    if (!ready || !enabled || !pitch || !el) return;
    const controller = new AbortController();
    let cancelled = false;
    let view: Awaited<ReturnType<typeof createStadium>> | undefined;
    const fallback = (error: unknown) => {
      if (cancelled) return;
      console.warn("Returning to the 2D match", error);
      setFailed(true);
      setMode("flat");
    };
    const resize = new ResizeObserver(() => redraw.current());
    import("./three/stadium")
      .then(async ({ createStadium }) => {
        if (cancelled) return;
        view = await createStadium(match, pitch, fallback, quality, controller.signal);
        if (cancelled) {
          view.dispose();
          return;
        }
        el.appendChild(view.canvas);
        resize.observe(el);
        setEngine(view);
      })
      .catch(fallback);
    return () => {
      cancelled = true;
      controller.abort();
      resize.disconnect();
      view?.dispose();
      setEngine(null);
    };
  }, [match, pitch, enabled, redraw, expanded, quality, ready]);

  // Reset transient movement axes when switching cameras
  useEffect(() => {
    keysRef.current.clear();
    const ctrl = controlRef.current;
    ctrl.forward = 0;
    ctrl.right = 0;
    ctrl.up = 0;
    ctrl.sprint = false;
    ctrl.lookDeltaX = 0;
    ctrl.lookDeltaY = 0;
    ctrl.zoomDelta = 0;
    ctrl.isLooking = false;
    if (mode !== "managerPov") {
      setActiveNpc(null);
      setFocusedNpc(null);
    }
    if (document.pointerLockElement && interactiveKind !== "manager" && interactiveKind !== "drone") {
      document.exitPointerLock?.();
    }
  }, [mode, interactiveKind]);

  // Global C hotkey to cycle 3D cameras + interactive WASD/mouse controls
  useEffect(() => {
    if (!enabled) return;
    const ctrl = controlRef.current;
    const keys = keysRef.current;
    const stageEl = host.current?.parentElement ?? null;
    let dragging = false;
    let lastX = 0;
    let lastY = 0;
    let dragDist = 0;
    let suppressNextClick = false;
    let rafId = 0;

    const syncAxes = () => {
      const fwd = Number(keys.has("KeyW") || keys.has("ArrowUp")) - Number(keys.has("KeyS") || keys.has("ArrowDown"));
      const right = Number(keys.has("KeyD") || keys.has("ArrowRight")) - Number(keys.has("KeyA") || keys.has("ArrowLeft"));
      const up = Number(keys.has("KeyE") || keys.has("Space")) - Number(keys.has("KeyQ") || keys.has("ControlLeft"));
      ctrl.forward = fwd;
      ctrl.right = right;
      ctrl.up = up;
      ctrl.sprint = keys.has("ShiftLeft") || keys.has("ShiftRight");
    };

    let pendingRedraw = 0;
    let pendingRedrawTimer = 0;
    const isSoftwareGl = (() => {
      try {
        const probe = document.createElement("canvas").getContext("webgl2");
        if (!probe) return true;
        const ext = probe.getExtension("WEBGL_debug_renderer_info");
        const gpu = String(probe.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : probe.RENDERER));
        probe.getExtension("WEBGL_lose_context")?.loseContext();
        return /SwiftShader|llvmpipe|softpipe|Software|Basic Render/i.test(gpu);
      } catch {
        return false;
      }
    })();
    const minInterval = isSoftwareGl ? 120 : 14;

    const scheduleRedraw = () => {
      if (pendingRedraw || pendingRedrawTimer) return;
      const elapsed = performance.now() - lastDrawMsRef.current;
      if (elapsed >= minInterval) {
        pendingRedraw = requestAnimationFrame(() => {
          pendingRedraw = 0;
          redraw.current();
        });
      } else {
        pendingRedrawTimer = window.setTimeout(() => {
          pendingRedrawTimer = 0;
          if (!pendingRedraw) {
            pendingRedraw = requestAnimationFrame(() => {
              pendingRedraw = 0;
              redraw.current();
            });
          }
        }, Math.max(8, minInterval - elapsed));
      }
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey || e.altKey) return;
      if (e.code === "Escape" && activeNpcRef.current) {
        setActiveNpc(null);
        e.preventDefault();
        return;
      }
      if (isTypingTarget(e.target)) return;
      if (document.querySelector(".modal-backdrop")) return;

      // Cycle cameras with C (disabled while an interaction drawer is open)
      if (e.code === "KeyC" && !e.ctrlKey && !e.repeat && !activeNpcRef.current) {
        setMode((prev) => {
          if (prev === "flat") return "director";
          const idx = ALL_3D_MODES.indexOf(prev);
          return ALL_3D_MODES[(idx + 1) % ALL_3D_MODES.length];
        });
        return;
      }

      if (!interactiveKind) return;

      // Manager POV: press E to interact with the targeted NPC or dugout prop
      if (interactiveKind === "manager" && e.code === "KeyE" && !e.ctrlKey && !e.repeat) {
        if (activeNpcRef.current) {
          ctrl.suppressReticle = false;
          setActiveNpc(null);
          return;
        }
        const candidate = engine?.metrics.interactTarget?.target ?? focusedNpcRef.current?.target ?? null;
        if (candidate && hasInteractionRef.current) {
          keys.clear();
          syncAxes();
          ctrl.suppressReticle = true;
          if (document.pointerLockElement) document.exitPointerLock?.();
          setActiveNpc(candidate);
          e.preventDefault();
          return;
        }
      }

      if (activeNpcRef.current) return;

      if (interactiveKind === "manager" || interactiveKind === "drone") {
        if (
          e.code === "KeyW" ||
          e.code === "KeyA" ||
          e.code === "KeyS" ||
          e.code === "KeyD" ||
          e.code === "ArrowUp" ||
          e.code === "ArrowDown" ||
          e.code === "ArrowLeft" ||
          e.code === "ArrowRight" ||
          e.code === "ShiftLeft" ||
          e.code === "ShiftRight" ||
          (interactiveKind === "drone" && (e.code === "KeyQ" || e.code === "KeyE" || e.code === "Space" || e.code === "ControlLeft"))
        ) {
          keys.add(e.code);
          syncAxes();
          if (e.code === "Space" || e.code.startsWith("Arrow")) {
            e.preventDefault();
            e.stopImmediatePropagation();
          }
          scheduleRedraw();
          return;
        }
        if (e.code === "KeyR" && !e.repeat) {
          ctrl.resetToken++;
          scheduleRedraw();
          return;
        }
        if (interactiveKind === "manager" && e.code === "KeyF" && !e.repeat) {
          ctrl.autoTrackBall = !ctrl.autoTrackBall;
          setAutoLook(ctrl.autoTrackBall);
          scheduleRedraw();
          return;
        }
      }

      if (interactiveKind === "player") {
        if ((e.code === "BracketLeft" || e.code === "BracketRight") && !e.repeat) {
          const delta = e.code === "BracketRight" ? 1 : -1;
          ctrl.playerSlotOffset = ctrl.playerSlotOffset == null ? (delta > 0 ? 0 : 21) : (ctrl.playerSlotOffset + delta + 22) % 22;
          setPovTargetLabel(`Slot #${ctrl.playerSlotOffset + 1}`);
          scheduleRedraw();
          return;
        }
        if (e.code === "KeyR" && !e.repeat) {
          ctrl.playerSlotOffset = null;
          ctrl.resetToken++;
          setPovTargetLabel("Auto · Carrier");
          scheduleRedraw();
        }
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (keys.delete(e.code)) {
        syncAxes();
      }
    };

    const onBlur = () => {
      keys.clear();
      syncAxes();
      dragging = false;
      ctrl.isLooking = false;
    };

    const onPointerDown = (e: PointerEvent) => {
      if (!interactiveKind || e.button !== 0) return;
      const t = e.target as HTMLElement | null;
      if (t && t.closest("button, select, input, a, .match-cam-hud, .mgr-panel, .mgr-interact-prompt, .replay-badge")) return;
      dragging = true;
      ctrl.isLooking = true;
      lastX = e.clientX;
      lastY = e.clientY;
      dragDist = 0;
    };

    const onPointerMove = (e: PointerEvent) => {
      if (!interactiveKind) return;
      if (document.pointerLockElement && stageEl && document.pointerLockElement === stageEl) {
        ctrl.lookDeltaX += e.movementX;
        ctrl.lookDeltaY += e.movementY;
        scheduleRedraw();
        return;
      }
      if (!dragging) return;
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      lastX = e.clientX;
      lastY = e.clientY;
      dragDist += Math.hypot(dx, dy);
      ctrl.lookDeltaX += dx;
      ctrl.lookDeltaY += dy;
      scheduleRedraw();
    };

    const onPointerUp = () => {
      if (!dragging) return;
      dragging = false;
      ctrl.isLooking = Boolean(stageEl && document.pointerLockElement === stageEl);
      if (dragDist > 4) suppressNextClick = true;
    };

    const onClickCapture = (e: MouseEvent) => {
      if (suppressNextClick || (stageEl && document.pointerLockElement === stageEl)) {
        suppressNextClick = false;
        e.stopPropagation();
        e.preventDefault();
      }
    };

    const onWheel = (e: WheelEvent) => {
      if (interactiveKind !== "manager" && interactiveKind !== "drone") return;
      const t = e.target as HTMLElement | null;
      if (t && t.closest(".match-cam-hud, .mgr-panel")) return;
      e.preventDefault();
      ctrl.zoomDelta += e.deltaY;
      scheduleRedraw();
    };

    const onPointerLockChange = () => {
      const locked = Boolean(stageEl && document.pointerLockElement === stageEl);
      setPointerLocked(locked);
      ctrl.isLooking = locked || dragging;
    };

    // Keep interactive movement & helicopter orbit responsive even when the match is paused,
    // without starving software WebGL renderers or blocking idle compositing.
    let timerId = 0;

    const needsTick = () =>
      mode === "helicopter" ||
      performance.now() < bottleAnimUntilRef.current ||
      ((interactiveKind === "manager" || interactiveKind === "drone") &&
        (ctrl.forward !== 0 || ctrl.right !== 0 || ctrl.up !== 0 || ctrl.lookDeltaX !== 0 || ctrl.lookDeltaY !== 0));

    const tick = () => {
      if (needsTick() && performance.now() - lastDrawMsRef.current >= minInterval) {
        redraw.current();
      }
      if (isSoftwareGl) {
        timerId = window.setTimeout(tick, minInterval);
      } else {
        rafId = requestAnimationFrame(tick);
      }
    };
    if (interactiveKind === "manager" || interactiveKind === "drone" || mode === "helicopter") {
      if (isSoftwareGl) {
        timerId = window.setTimeout(tick, minInterval);
      } else {
        rafId = requestAnimationFrame(tick);
      }
    }

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    document.addEventListener("pointerlockchange", onPointerLockChange);
    stageEl?.addEventListener("pointerdown", onPointerDown);
    stageEl?.addEventListener("click", onClickCapture, true);
    stageEl?.addEventListener("wheel", onWheel, { passive: false });

    return () => {
      cancelAnimationFrame(rafId);
      cancelAnimationFrame(pendingRedraw);
      window.clearTimeout(pendingRedrawTimer);
      window.clearTimeout(timerId);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      document.removeEventListener("pointerlockchange", onPointerLockChange);
      stageEl?.removeEventListener("pointerdown", onPointerDown);
      stageEl?.removeEventListener("click", onClickCapture, true);
      stageEl?.removeEventListener("wheel", onWheel);
    };
  }, [enabled, interactiveKind, mode, redraw, expanded, engine]);

  const requestLock = useCallback(() => {
    const stageEl = host.current?.parentElement;
    if (!stageEl) return;
    try {
      if (document.pointerLockElement === stageEl) {
        document.exitPointerLock?.();
      } else {
        const res = stageEl.requestPointerLock?.() as unknown;
        if (res && typeof (res as Promise<unknown>).catch === "function") {
          (res as Promise<unknown>).catch(() => {});
        }
      }
    } catch {
      // Ignore environments where Pointer Lock is disallowed
    }
  }, []);

  const resetRig = useCallback(() => {
    const ctrl = controlRef.current;
    ctrl.resetToken++;
    if (interactiveKind === "player") {
      ctrl.playerSlotOffset = null;
      setPovTargetLabel("Auto · Carrier");
    }
    redraw.current();
  }, [interactiveKind, redraw]);

  const toggleAutoLook = useCallback(() => {
    const ctrl = controlRef.current;
    ctrl.autoTrackBall = !ctrl.autoTrackBall;
    setAutoLook(ctrl.autoTrackBall);
    redraw.current();
  }, [redraw]);

  const stepPovPlayer = useCallback(
    (delta: number) => {
      const ctrl = controlRef.current;
      ctrl.playerSlotOffset = ctrl.playerSlotOffset == null ? (delta > 0 ? 0 : 21) : (ctrl.playerSlotOffset + delta + 22) % 22;
      setPovTargetLabel(`Slot #${ctrl.playerSlotOffset + 1}`);
      redraw.current();
    },
    [redraw],
  );

  // Sync active POV player name lightly without 60Hz React renders
  useEffect(() => {
    if (mode !== "playerPov" || !engine) return;
    const id = window.setInterval(() => {
      const name = engine.metrics.povPlayer;
      if (name) {
        const suffix = controlRef.current.playerSlotOffset == null ? " (auto)" : "";
        setPovTargetLabel(`${name}${suffix}`);
      }
    }, 300);
    return () => window.clearInterval(id);
  }, [mode, engine]);

  // Lightly poll Manager POV targeted NPC without 60Hz React state churn
  useEffect(() => {
    if (mode !== "managerPov" || !engine || !managerInteraction) {
      setFocusedNpc(null);
      return;
    }
    let lastSig = "";
    const sync = () => {
      const next = engine.metrics.interactTarget;
      const sig = next ? `${next.target.id}:${Math.round(next.distance)}:${next.target.warming ? 1 : 0}` : "";
      if (sig !== lastSig) {
        lastSig = sig;
        setFocusedNpc(next ? { ...next, target: { ...next.target } } : null);
      }
    };
    sync();
    const id = window.setInterval(sync, 120);
    return () => window.clearInterval(id);
  }, [mode, engine, managerInteraction]);

  const engageNpc = useCallback((target: WorldInteractable) => {
    keysRef.current.clear();
    const ctrl = controlRef.current;
    ctrl.forward = 0;
    ctrl.right = 0;
    ctrl.up = 0;
    ctrl.sprint = false;
    ctrl.suppressReticle = true;
    if (document.pointerLockElement) document.exitPointerLock?.();
    setActiveNpc(target);
  }, []);

  useEffect(() => {
    controlRef.current.suppressReticle = Boolean(activeNpc);
    if (mode === "managerPov" && engine) redraw.current();
  }, [activeNpc, mode, engine, redraw]);

  const stadium = useMemo(() => {
    if (!enabled || !engine) return null;
    const draw = (
      ctx: CanvasRenderingContext2D,
      f: MatchFrame,
      actors: MatchActors,
      events: MatchEvent[],
      opts: ViewOptions,
    ) => {
      lastDrawMsRef.current = performance.now();
      return engine.draw(mode, ctx, f, actors, events, opts, controlRef.current);
    };
    return { mode, draw };
  }, [enabled, engine, mode]);

  const selector = (
    <>
      <select
        className="match-view-select"
        aria-label="Match view and camera"
        title="Match view and camera (press C to cycle 3D cameras)"
        value={mode}
        onChange={(e) => {
          setFailed(false);
          setMode(e.target.value as Mode);
        }}
      >
        <option value="flat">2D · Tactical</option>
        {CAMERA_GROUPS.map((group) => (
          <optgroup key={group.id} label={group.label}>
            {CAMERA_MODES.filter((m) => m.group === group.id).map((m) => (
              <option key={m.id} value={m.id}>
                {m.label}
              </option>
            ))}
          </optgroup>
        ))}
      </select>
      {mode !== "flat" && (
        <select
          className="match-quality-select"
          aria-label="3D graphics quality"
          title={
            quality !== requested
              ? "Reduced to reserve memory. Your preferred quality is saved. Select Custom in AI settings to override."
              : "3D graphics quality"
          }
          value={quality}
          onChange={(e) => {
            const value = e.currentTarget.value as Quality;
            localStorage.setItem(qualityKey, value);
            setQuality(value);
          }}
        >
          {Object.entries(presets).map(([key, q]) => (
            <option key={key} value={key}>
              {q.label}
              {key === quality && quality !== requested ? " (auto)" : ""}
            </option>
          ))}
        </select>
      )}
      {(live || enabled) && <ResourceMonitor engine={engine} pressure={pressure} />}
      {failed && (
        <span className="small" role="status">
          3D unavailable. Using 2D.
        </span>
      )}
      {enabled && !stadium && (
        <span role="status" className="small">
          Loading stadium…
        </span>
      )}
    </>
  );

  const handleSwitchCamera = useCallback((next: "dugoutSeat" | "coOp" | "broadcast" | "managerPov") => {
    setActiveNpc(null);
    setMode(next);
  }, []);

  const handleKickBottle = useCallback(() => {
    const ctrl = controlRef.current;
    ctrl.bottleKickToken = (ctrl.bottleKickToken ?? 0) + 1;
    // Keep physical arc animated when paused (shorter window on low-concurrency/software environments)
    const isSoftware = typeof navigator !== "undefined" && (navigator.hardwareConcurrency || 4) <= 4;
    bottleAnimUntilRef.current = performance.now() + (isSoftware ? 1600 : 4500);
    redraw.current();
  }, [redraw]);

  const camHud =
    enabled && stadium && (interactiveKind || mode === "dugoutSeat") ? (
      <div className="match-cam-hud" role="region" aria-label="Interactive camera controls">
        <span className="match-cam-hud-label">
          {interactiveKind === "player" ? `Player POV · ${povTargetLabel}` : descriptor?.label.replace(/^3D · /, "")}
        </span>
        <span className="match-cam-hud-hint">
          {mode === "dugoutSeat" ? "Seated in the technical area" : descriptor?.hint}
        </span>
        <div className="match-cam-hud-actions">
          {mode === "dugoutSeat" && (
            <button type="button" className="match-cam-btn is-active" onClick={() => setMode("managerPov")}>
              Stand up (Manager POV)
            </button>
          )}
          {(interactiveKind === "manager" || interactiveKind === "drone") && (
            <button type="button" className="match-cam-btn" onClick={requestLock}>
              {pointerLocked ? "Unlock mouse (Esc)" : "Lock mouse"}
            </button>
          )}
          {interactiveKind === "manager" && (
            <button
              type="button"
              className={`match-cam-btn${autoLook ? " is-active" : ""}`}
              onClick={toggleAutoLook}
              aria-pressed={autoLook}
            >
              Auto-look: {autoLook ? "On" : "Off"}
            </button>
          )}
          {interactiveKind === "player" && (
            <>
              <button type="button" className="match-cam-btn" onClick={() => stepPovPlayer(-1)} aria-label="Previous player POV">
                ◀ Prev
              </button>
              <button type="button" className="match-cam-btn" onClick={() => stepPovPlayer(1)} aria-label="Next player POV">
                Next ▶
              </button>
            </>
          )}
          {interactiveKind && (
            <button type="button" className="match-cam-btn" onClick={resetRig}>
              {interactiveKind === "player" ? "Auto" : "Reset"}
            </button>
          )}
        </div>
      </div>
    ) : null;

  const layer = enabled ? (
    <>
      {camHud}
      {mode === "managerPov" && stadium && managerInteraction && (
        <ManagerReticle
          focused={focusedNpc}
          activeOpen={activeNpc !== null}
          disabled={managerInteraction.disabled}
          onEngage={engageNpc}
        />
      )}
      {mode === "managerPov" && stadium && managerInteraction && activeNpc && (
        <ManagerInteractPanel
          target={activeNpc}
          bridge={managerInteraction}
          onClose={() => setActiveNpc(null)}
          onSwitchCamera={handleSwitchCamera}
          onKickBottle={handleKickBottle}
        />
      )}
      <div aria-hidden="true" className="match-stadium" ref={host} />
    </>
  ) : null;

  return { stadium, selector, layer };
}
