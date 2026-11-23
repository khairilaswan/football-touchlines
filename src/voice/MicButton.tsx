import { useRef, useState } from "react";
import { voiceApi } from "./api";

/**
 * Hold-to-talk voice input: records while pressed (or between two clicks),
 * then faster-whisper on this PC turns it into words for the chat box. The
 * words are put in the box to check before sending; nothing is sent by itself.
 */
export default function MicButton({ onText, onStart, disabled }: { onText: (text: string) => void; onStart?: () => void; disabled?: boolean }) {
  const [state, setState] = useState<"idle" | "recording" | "working">("idle");
  const [error, setError] = useState<string | null>(null);
  const rec = useRef<MediaRecorder | null>(null);
  const chunks = useRef<Blob[]>([]);

  const start = async () => {
    if (state !== "idle" || disabled) return;
    setError(null);
    onStart?.();
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const r = new MediaRecorder(stream);
      chunks.current = [];
      r.ondataavailable = (e) => e.data.size > 0 && chunks.current.push(e.data);
      r.onstop = async () => {
        stream.getTracks().forEach((t) => t.stop());
        setState("working");
        try {
          const blob = new Blob(chunks.current, { type: r.mimeType });
          const b64 = await toBase64(blob);
          const text = (await voiceApi.listen(b64)).trim();
          if (text) onText(text);
          else setError("Nothing heard.");
        } catch (e) {
          setError(String(e));
        } finally {
          setState("idle");
        }
      };
      rec.current = r;
      r.start();
      setState("recording");
    } catch (e) {
      setError(`No microphone: ${e}`);
      setState("idle");
    }
  };

  const finish = () => {
    if (state === "recording") rec.current?.stop();
  };

  return (
    <>
      <button
        type="button"
        className={`secondary mic ${state}`}
        disabled={disabled || state === "working"}
        onClick={() => (state === "recording" ? finish() : start())}
        aria-label={state === "recording" ? "Stop and use what I said" : "Speak instead of typing"}
        data-tip={error ?? (state === "recording" ? "Listening… click again when you are done." : "Speak instead of typing (voice input on this PC). The words go in the box for you to check.")}
      >
        {state === "recording" ? "● Stop" : state === "working" ? "…" : "Speak"}
      </button>
    </>
  );
}

function toBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result).split(",")[1] ?? "");
    r.onerror = () => reject(r.error);
    r.readAsDataURL(blob);
  });
}
