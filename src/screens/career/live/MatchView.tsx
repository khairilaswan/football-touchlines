import { ResourceMonitor, useMatchResources } from "./ResourceMonitor";
import { useCallback, useEffect, useMemo, useRef, useState, type MutableRefObject, type SetStateAction } from "react";
import type { LiveStart, MatchEvent, PlayedMatch, Shout } from "../../../types";
import type { MatchActors, MatchFrame, Pitch } from "./matchFrame";
import type { createStadium } from "./three/stadium";
import type { ViewOptions } from "./three/overlays";
import {
  CAMERA_GROUPS,
  CAMERA_MODE_MAP,
  CAMERA_MODES,
  createCameraControlInput,
} from "./three/cameras";
import { presets, savedQuality, type Quality } from "./three/quality";
import { openingView, savedView, shortOfMemory, type ViewMode as Mode } from "./openingView";
import type { FocusedInteractable, WorldInteractable } from "./three/managerInteract";
import {
  createTrespassTracker,
  stepTrespassTracker,
  type ManagerZoneStatus,
} from "./three/touchlinePresence";
import { ManagerInteractPanel, ManagerReticle, type ManagerInteractionBridge } from "./ManagerInteractPanel";
import "./match-view.css";

const MANAGER_QUICK_SHOUTS: {
  key: "Digit1" | "Digit2" | "Digit3" | "Digit4";
  num: string;
  shout: "encourage" | "demand_more" | "calm_down" | "focus";
  label: string;
}[] = [
  { key: "Digit1", num: "1", shout: "encourage", label: "Encourage" },
  { key: "Digit2", num: "2", shout: "demand_more", label: "Demand" },
  { key: "Digit3", num: "3", shout: "calm_down", label: "Calm" },
  { key: "Digit4", num: "4", shout: "focus", label: "Focus" },
];

const ALL_3D_MODES = CAMERA_MODES.map((m) => m.id);
const qualityKey = "fsw.match.quality";
const preference = "fsw.match.view";

function isTypingTarget(target: EventTarget | null) {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

let cachedSoftwareGl: boolean | null = null;
function isSoftwareRenderer(): boolean {
  if (cachedSoftwareGl !== null) return cachedSoftwareGl;
  try {
    const probe = document.createElement("canvas").getContext("webgl2");
    if (!probe) {
      cachedSoftwareGl = true;
      return true;
    }
    const ext = probe.getExtension("WEBGL_debug_renderer_info");
    const gpu = String(probe.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : probe.RENDERER));
    probe.getExtension("WEBGL_lose_context")?.loseContext();
    cachedSoftwareGl = /SwiftShader|llvmpipe|softpipe|Software|Basic Render/i.test(gpu);
    return cachedSoftwareGl;
  } catch {
    cachedSoftwareGl = false;
    return false;
  }
}

/** The existing canvas stays mounted as a transparent HUD, or takes back
 * the whole picture if WebGL is unavailable. Only the match owns the clock.
 * `first` is the view for a player who has never picked one, 3D by default. */
export function useMatchView(
  match: LiveStart | PlayedMatch,
  pitch: Pitch | null,
  redraw: MutableRefObject<() => void>,
  expanded = false,
  managerInteraction?: ManagerInteractionBridge,
  first?: Mode,
  suppress3D = false,
) {
  const [mode, setMode] = useState<Mode>(() => openingView(localStorage.getItem(preference), isSoftwareRenderer, first));
  // A view is settled once the player picks one, or once 3D proves too much
  // for this PC. Only a settled view is saved, and only an unsettled one may
  // go back to 2D for being slow.
  const settled = useRef(savedView(localStorage.getItem(preference)) !== null);
  const [requested, setQuality] = useState<Quality>(() => savedQuality(localStorage.getItem(qualityKey), navigator.hardwareConcurrency));
  const [fallback, setFallback] = useState<string | null>(null);
  const pick = useCallback((next: SetStateAction<Mode>) => {
    settled.current = true;
    setFallback(null);
    setMode(next);
  }, []);
  const backTo2D = useCallback((why: string) => {
    settled.current = true;
    setFallback(why);
    setMode("flat");
  }, []);
  const [pointerLocked, setPointerLocked] = useState(false);
  const [autoLook, setAutoLook] = useState(false);
  const [binoculars, setBinoculars] = useState(false);
  const [returnToManager, setReturnToManager] = useState(false);
  const [povTargetLabel, setPovTargetLabel] = useState<string>("Auto · Carrier");
  const [focusedNpc, setFocusedNpc] = useState<FocusedInteractable | null>(null);
  const [activeNpc, setActiveNpc] = useState<WorldInteractable | null>(null);
  const [managerZone, setManagerZone] = useState<ManagerZoneStatus | null>(null);
  const [ballDistance, setBallDistance] = useState<number>(0);
  const [shoutToast, setShoutToast] = useState<{ title: string; text: string } | null>(null);
  const [showControlsHelp, setShowControlsHelp] = useState(false);
  const host = useRef<HTMLDivElement>(null);
  const [engine, setEngine] = useState<Awaited<ReturnType<typeof createStadium>> | null>(null);
  const controlRef = useRef(createCameraControlInput());
  const keysRef = useRef(new Set<string>());
  const lastDrawMsRef = useRef(0);
  const bottleAnimUntilRef = useRef(0);
  const toastTimerRef = useRef<number>(0);
  const trespassRef = useRef(createTrespassTracker());
  const lastSyncMsRef = useRef(performance.now());
  const activeNpcRef = useRef<WorldInteractable | null>(null);
  activeNpcRef.current = activeNpc;
  const focusedNpcRef = useRef<FocusedInteractable | null>(null);
  focusedNpcRef.current = focusedNpc;
  const interactionRef = useRef<ManagerInteractionBridge | undefined>(managerInteraction);
  interactionRef.current = managerInteraction;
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
    if (settled.current) localStorage.setItem(preference, mode);
  }, [mode]);

  useEffect(() => {
    if (!settled.current && mode !== "flat" && shortOfMemory(plan)) backTo2D("Using 2D to save memory.");
  }, [mode, plan, backTo2D]);

  useEffect(() => {
    const el = host.current;
    if (!ready || !enabled || !pitch || !el) return;
    const controller = new AbortController();
    let cancelled = false;
    let view: Awaited<ReturnType<typeof createStadium>> | undefined;
    const onError = (error: unknown) => {
      if (cancelled) return;
      console.warn("Returning to the 2D match", error);
      backTo2D("3D unavailable. Using 2D.");
    };
    const resize = new ResizeObserver(() => redraw.current());
    import("./three/stadium")
      .then(async ({ createStadium }) => {
        if (cancelled) return;
        view = await createStadium(match, pitch, onError, quality, controller.signal);
        if (cancelled) {
          view.dispose();
          return;
        }
        el.appendChild(view.canvas);
        resize.observe(el);
        setEngine(view);
      })
      .catch(onError);
    return () => {
      cancelled = true;
      controller.abort();
      resize.disconnect();
      view?.dispose();
      setEngine(null);
    };
  }, [match, pitch, enabled, redraw, expanded, quality, ready, backTo2D]);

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
    ctrl.binoculars = false;
    setBinoculars(false);
    setShowControlsHelp(false);
    if (mode !== "managerPov") {
      setActiveNpc(null);
      setFocusedNpc(null);
      setManagerZone(null);
    } else {
      setReturnToManager(false);
    }
    if (document.pointerLockElement && interactiveKind !== "manager" && interactiveKind !== "drone") {
      document.exitPointerLock?.();
    }
  }, [mode, interactiveKind]);

  const showToast = useCallback((title: string, text: string, ms = 3800) => {
    window.clearTimeout(toastTimerRef.current);
    setShoutToast({ title, text });
    toastTimerRef.current = window.setTimeout(() => setShoutToast(null), ms);
  }, []);

  useEffect(() => () => window.clearTimeout(toastTimerRef.current), []);

  const triggerQuickShout = useCallback(
    async (shout: "encourage" | "demand_more" | "calm_down" | "focus", label: string) => {
      const bridge = interactionRef.current;
      if (!bridge || bridge.disabled) return;
      const ctrl = controlRef.current;
      ctrl.gestureKind = shout;
      ctrl.gestureToken = (ctrl.gestureToken ?? 0) + 1;
      bottleAnimUntilRef.current = Math.max(bottleAnimUntilRef.current, performance.now() + (isSoftwareRenderer() ? 250 : 750));
      redraw.current();
      try {
        const reply = bridge.teamShout ? await bridge.teamShout(shout as Shout) : null;
        showToast(`Touchline · ${label}`, reply ?? "Your voice carries across the pitch.");
      } catch (err) {
        showToast(`Touchline · ${label}`, String(err));
      }
    },
    [redraw, showToast],
  );

  const toggleBinoculars = useCallback(() => {
    const ctrl = controlRef.current;
    const next = !ctrl.binoculars;
    ctrl.binoculars = next;
    setBinoculars(next);
    bottleAnimUntilRef.current = Math.max(bottleAnimUntilRef.current, performance.now() + (isSoftwareRenderer() ? 250 : 600));
    redraw.current();
  }, [redraw]);

  // Global C hotkey to cycle 3D cameras + interactive WASD/mouse controls
  useEffect(() => {
    if (!enabled || suppress3D) return;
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
    const isSoftwareGl = isSoftwareRenderer();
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
        e.stopImmediatePropagation();
        return;
      }
      if (isTypingTarget(e.target)) return;
      if (document.querySelector(".modal-backdrop")) return;

      // Cycle cameras with C (disabled while an interaction drawer is open)
      if (e.code === "KeyC" && !e.ctrlKey && !e.repeat && !activeNpcRef.current) {
        pick((prev) => {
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
          ctrl.binoculars = false;
          setBinoculars(false);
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
          if (ctrl.binoculars) {
            ctrl.binoculars = false;
            setBinoculars(false);
          }
          scheduleRedraw();
          return;
        }
        if (interactiveKind === "manager" && e.code === "KeyF" && !e.repeat) {
          ctrl.autoTrackBall = !ctrl.autoTrackBall;
          setAutoLook(ctrl.autoTrackBall);
          scheduleRedraw();
          return;
        }
        if (interactiveKind === "manager" && e.code === "KeyB" && !e.ctrlKey && !e.repeat) {
          toggleBinoculars();
          e.preventDefault();
          return;
        }
        if (interactiveKind === "manager" && !e.ctrlKey && !e.repeat) {
          const quick = MANAGER_QUICK_SHOUTS.find((q) => q.key === e.code);
          if (quick && hasInteractionRef.current) {
            void triggerQuickShout(quick.shout, quick.label);
            e.preventDefault();
            return;
          }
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
      if (dragDist > 4) {
        suppressNextClick = true;
        // Clear suppression on next macrotask so a drag without a subsequent canvas click
        // never swallows a later button click inside the Manager interaction panel or HUD.
        window.setTimeout(() => {
          suppressNextClick = false;
        }, 0);
      }
    };

    const onClickCapture = (e: MouseEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && t.closest(".mgr-panel, .match-cam-hud, .mgr-zone-banner, .mgr-interact-prompt")) {
        suppressNextClick = false;
        return;
      }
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
  }, [enabled, suppress3D, interactiveKind, mode, redraw, expanded, engine, pick, toggleBinoculars, triggerQuickShout]);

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
    if (ctrl.binoculars) {
      ctrl.binoculars = false;
      setBinoculars(false);
    }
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

  // Lightly poll Manager POV targeted NPC, technical area zone, and trespass warnings without 60Hz React state churn
  useEffect(() => {
    if (mode !== "managerPov" || !engine || !managerInteraction) {
      setFocusedNpc(null);
      setManagerZone(null);
      return;
    }
    let lastSig = "";
    let lastZoneSig = "";
    let lastBallDist = -1;
    trespassRef.current = createTrespassTracker();
    lastSyncMsRef.current = performance.now();
    const sync = () => {
      const nowMs = performance.now();
      const dtSec = Math.max(0.01, Math.min(0.25, (nowMs - lastSyncMsRef.current) / 1000));
      lastSyncMsRef.current = nowMs;

      const next = engine.metrics.interactTarget;
      const sig = next ? `${next.target.id}:${Math.round(next.distance)}:${next.target.warming ? 1 : 0}` : "";
      if (sig !== lastSig) {
        lastSig = sig;
        setFocusedNpc(next ? { ...next, target: { ...next.target } } : null);
      }

      const zStatus = engine.metrics.managerZone;
      const zSig = zStatus ? `${zStatus.zone}:${zStatus.label}` : "";
      if (zSig !== lastZoneSig) {
        lastZoneSig = zSig;
        setManagerZone(zStatus ? { ...zStatus } : null);
      }

      const roundedDist = Math.round(engine.metrics.ballDistance ?? 0);
      if (roundedDist !== lastBallDist) {
        lastBallDist = roundedDist;
        setBallDistance(roundedDist);
      }

      if (zStatus && !activeNpcRef.current) {
        const ev = stepTrespassTracker(trespassRef.current, zStatus.zone, dtSec, nowMs / 1000);
        if (ev.callout) {
          showToast("Fourth Official", ev.callout, 4500);
        }
        if (ev.shouldEscalateOfficial) {
          const bridge = interactionRef.current;
          const view = bridge?.touch;
          const cd = view?.cooldown_mins ?? 3;
          const liveRemaining =
            view && view.last_minute != null && cd > 0
              ? Math.max(0, view.last_minute + cd - bridge!.nowMinute)
              : (view?.ready_in ?? 0);
          const canEscalate =
            bridge &&
            !bridge.disabled &&
            view &&
            !view.banned &&
            view.sent_off === null &&
            !view.blocked &&
            liveRemaining <= 0;
          if (canEscalate) {
            void bridge
              .confront("fourth_official", "protest", "Strayed into the opposing manager's technical area!")
              .then((res) => {
                const line = res.scene[0]?.text ?? res.landed[0];
                if (line) showToast("Fourth Official", line, 5000);
              })
              .catch(() => {});
          }
        }
      }
    };
    sync();
    const id = window.setInterval(sync, 120);
    return () => window.clearInterval(id);
  }, [mode, engine, managerInteraction, showToast]);

  const engageNpc = useCallback((target: WorldInteractable) => {
    keysRef.current.clear();
    const ctrl = controlRef.current;
    ctrl.forward = 0;
    ctrl.right = 0;
    ctrl.up = 0;
    ctrl.sprint = false;
    ctrl.suppressReticle = true;
    ctrl.binoculars = false;
    setBinoculars(false);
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
      const hits = engine.draw(mode, ctx, f, actors, events, opts, controlRef.current);
      if (!settled.current && engine.metrics.overloaded) backTo2D("3D ran too slowly here. Using 2D.");
      return hits;
    };
    return { mode, draw, listener: engine.listener };
  }, [enabled, engine, mode, backTo2D]);

  const selector = (
    <>
      <select
        className="match-view-select"
        aria-label="Match view and camera"
        title="Match view and camera (press C to cycle 3D cameras)"
        value={mode}
        onChange={(e) => {
          setReturnToManager(false);
          pick(e.target.value as Mode);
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
      {fallback && (
        <span className="small" role="status">
          {fallback}
        </span>
      )}
      {enabled && !stadium && (
        <span role="status" className="small">
          Loading stadium…
        </span>
      )}
    </>
  );

  const handleSwitchCamera = useCallback((next: "dugoutSeat" | "coOp" | "broadcast" | "director" | "managerPov") => {
    setActiveNpc(null);
    setReturnToManager(next !== "managerPov");
    pick(next);
  }, [pick]);

  const handleKickBottle = useCallback(() => {
    const ctrl = controlRef.current;
    ctrl.bottleKickToken = (ctrl.bottleKickToken ?? 0) + 1;
    // Keep physical arc animated when paused (shorter window on software WebGL)
    bottleAnimUntilRef.current = performance.now() + (isSoftwareRenderer() ? 1400 : 4500);
    redraw.current();
  }, [redraw]);

  const zonePillClass =
    managerZone?.zone === "rival_zone"
      ? "is-danger"
      : managerZone?.zone === "straying"
        ? "is-warn"
        : managerZone?.zone === "touchline_edge"
          ? "is-edge"
          : "is-ok";

  const showReturnHud = returnToManager && mode !== "managerPov";
  const isManagerHud = interactiveKind === "manager";
  const camHud =
    enabled && !suppress3D && stadium && (interactiveKind || mode === "dugoutSeat" || showReturnHud) ? (
      <div className="match-cam-hud" data-testid="match-cam-hud" role="region" aria-label="Interactive camera controls">
        <div className="match-cam-hud-zone">
          <span className="match-cam-hud-label">
            {interactiveKind === "player" ? `Player POV · ${povTargetLabel}` : descriptor?.label.replace(/^3D · /, "")}
          </span>
          {isManagerHud && managerZone && (
            <span className={`mgr-zone-pill ${zonePillClass}`} role="status">
              {managerZone.label}
            </span>
          )}
          {!isManagerHud && (
            <span className="match-cam-hud-hint">
              {mode === "dugoutSeat"
                ? "Seated in the technical area"
                : showReturnHud
                  ? "Viewing dugout feed"
                  : descriptor?.hint}
            </span>
          )}
        </div>

        {(mode === "dugoutSeat" || showReturnHud) && (
          <>
            <span className="match-cam-hud-sep" aria-hidden="true" />
            <div className="match-cam-hud-actions">
              <button
                type="button"
                className="match-cam-btn is-active"
                onClick={() => {
                  setReturnToManager(false);
                  pick("managerPov");
                }}
              >
                {mode === "dugoutSeat" ? "Stand up (Manager POV)" : "Return to Manager POV"}
              </button>
            </div>
          </>
        )}

        {isManagerHud && managerInteraction && !managerInteraction.disabled && (
          <>
            <span className="match-cam-hud-sep" aria-hidden="true" />
            <span className="mgr-quick-shouts" role="group" aria-label="Quick touchline shouts">
              {MANAGER_QUICK_SHOUTS.map((q) => (
                <button
                  key={q.shout}
                  type="button"
                  className="match-cam-btn"
                  title={`Quick touchline shout (${q.num}): ${q.label}`}
                  onClick={() => void triggerQuickShout(q.shout, q.label)}
                >
                  <span className="mgr-keycap" aria-hidden="true">{q.num}</span>
                  <span>{q.label}</span>
                </button>
              ))}
            </span>
          </>
        )}

        {interactiveKind && (
          <>
            <span className="match-cam-hud-sep" aria-hidden="true" />
            <div className="match-cam-hud-actions">
              {isManagerHud && (
                <button
                  type="button"
                  className={`match-cam-btn${binoculars ? " is-active" : ""}`}
                  onClick={toggleBinoculars}
                  aria-pressed={binoculars}
                  title="Toggle touchline binoculars zoom (B)"
                >
                  Binoculars
                </button>
              )}
              {(isManagerHud || interactiveKind === "drone") && (
                <button
                  type="button"
                  className={`match-cam-btn${pointerLocked ? " is-active" : ""}`}
                  onClick={requestLock}
                  title={pointerLocked ? "Unlock mouse (Esc)" : "Lock mouse for free look"}
                >
                  {pointerLocked ? "Unlock" : "Lock"}
                </button>
              )}
              {isManagerHud && (
                <button
                  type="button"
                  className={`match-cam-btn${autoLook ? " is-active" : ""}`}
                  onClick={toggleAutoLook}
                  aria-pressed={autoLook}
                  title={`Auto-look at ball: ${autoLook ? "On" : "Off"}`}
                >
                  Auto-look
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
              <button type="button" className="match-cam-btn" onClick={resetRig} title="Reset camera position (R)">
                {interactiveKind === "player" ? "Auto" : "Reset"}
              </button>
              {isManagerHud && (
                <button
                  type="button"
                  className={`match-cam-btn match-cam-help-btn${showControlsHelp ? " is-active" : ""}`}
                  onClick={() => setShowControlsHelp((v) => !v)}
                  aria-expanded={showControlsHelp}
                  aria-label="Toggle Manager POV keyboard controls"
                  title="Manager POV controls"
                >
                  ?
                </button>
              )}
            </div>
          </>
        )}

        {isManagerHud && showControlsHelp && (
          <div className="match-cam-help-popover" role="region" aria-label="Manager POV keyboard shortcuts">
            <span className="match-cam-help-item"><kbd>WASD</kbd> Move</span>
            <span className="match-cam-help-item"><kbd>Drag</kbd> Look</span>
            <span className="match-cam-help-item"><kbd>E</kbd> Interact</span>
            <span className="match-cam-help-item"><kbd>B</kbd> Binoculars</span>
            <span className="match-cam-help-item"><kbd>1–4</kbd> Shouts</span>
            <span className="match-cam-help-item"><kbd>R</kbd> Reset</span>
          </div>
        )}
      </div>
    ) : null;

  const layer = enabled ? (
    <>
      {!suppress3D && mode === "managerPov" && stadium && managerZone && managerZone.warning && !activeNpc && !managerInteraction?.disabled && (
        <div
          className={`mgr-zone-banner${managerZone.zone === "rival_zone" ? " is-danger" : ""}`}
          role="alert"
        >
          <span>{managerZone.warning}</span>
          <button type="button" className="match-cam-btn is-active" onClick={resetRig}>
            Return to Box (R)
          </button>
        </div>
      )}
      {!suppress3D && mode === "managerPov" && shoutToast && !activeNpc && (
        <div className="mgr-shout-toast" role="status" aria-live="polite">
          <strong>{shoutToast.title}:</strong> {shoutToast.text}
        </div>
      )}
      {camHud}
      {!suppress3D && mode === "managerPov" && stadium && managerInteraction && (
        <ManagerReticle
          focused={focusedNpc}
          activeOpen={activeNpc !== null}
          disabled={managerInteraction.disabled}
          telemetry={managerInteraction.telemetry}
          binoculars={binoculars}
          ballDistance={ballDistance}
          onEngage={engageNpc}
        />
      )}
      {!suppress3D && mode === "managerPov" && stadium && managerInteraction && activeNpc && (
        <ManagerInteractPanel
          target={activeNpc}
          bridge={managerInteraction}
          onClose={() => setActiveNpc(null)}
          onSwitchCamera={handleSwitchCamera}
          onKickBottle={handleKickBottle}
        />
      )}
      <div
        aria-hidden="true"
        className="match-stadium"
        ref={host}
        style={suppress3D ? { display: "none" } : undefined}
      />
    </>
  ) : null;

  return { stadium, selector, layer, mode, metrics: engine?.metrics ?? null, stadiumCanvas: engine?.canvas ?? null };
}
