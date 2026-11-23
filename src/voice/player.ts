import { useEffect, useState } from "react";
import { voiceApi, type Utterance } from "./api";

/**
 * Plays spoken lines, one sentence at a time: the first sentence plays
 * while the next is being made. Each line goes through its room (office
 * echo, the dressing room's tiles, the phone line). The words are always on
 * screen; a sentence that fails to load is simply skipped.
 */

export interface PlayState {
  speaking: boolean;
  /** `who.key()` of the person talking. */
  who: string | null;
  speaker: string | null;
  /** The sentence being heard (the caption). */
  text: string | null;
  /** The conversation and line being read, when it came from a chat. */
  conv: number | null;
  turn: number | null;
  error: string | null;
}

const IDLE: PlayState = { speaking: false, who: null, speaker: null, text: null, conv: null, turn: null, error: null };

type Item = { utt: Utterance; conv: number | null; turn: number | null };

let ctx: AudioContext | null = null;
let master: GainNode | null = null;
const rooms = new Map<string, AudioNode>();
let queue: Item[] = [];
let generation = 0;
let running = false;
let current: AudioBufferSourceNode | null = null;
let state: PlayState = IDLE;
const listeners = new Set<(s: PlayState) => void>();

function set(s: Partial<PlayState>) {
  state = { ...state, ...s };
  listeners.forEach((l) => l(state));
}

export function audio(): AudioContext {
  if (!ctx) {
    ctx = new AudioContext();
    master = ctx.createGain();
    master.connect(ctx.destination);
  }
  if (ctx.state === "suspended") ctx.resume().catch(() => {});
  return ctx;
}

/** A room's echo: stereo noise that dies away over `seconds`. */
export function impulse(c: AudioContext, seconds: number, decay: number): AudioBuffer {
  const len = Math.max(1, Math.floor(c.sampleRate * seconds));
  const buf = c.createBuffer(2, len, c.sampleRate);
  for (let ch = 0; ch < 2; ch++) {
    const d = buf.getChannelData(ch);
    for (let i = 0; i < len; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / len, decay);
  }
  return buf;
}

/** Echo length, decay and how much of it is heard, per room. */
const ROOMS: Record<string, [number, number, number]> = {
  office: [0.45, 3, 0.14],
  home: [0.35, 3.5, 0.1],
  dressing_room: [1.0, 2.2, 0.3],
  press_room: [0.8, 2.6, 0.22],
  training_ground: [0.18, 4, 0.06],
  stadium: [2.0, 2.0, 0.26],
};

/** The input of a room's sound chain (it ends at the master volume). */
function room(name: string): AudioNode {
  const c = audio();
  const hit = rooms.get(name);
  if (hit) return hit;
  const input = c.createGain();
  if (name === "phone") {
    // A phone line: only the middle of the voice gets through, slightly rough.
    const hp = c.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = 380;
    const lp = c.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.value = 3200;
    const shape = c.createWaveShaper();
    const curve = new Float32Array(1024);
    for (let i = 0; i < curve.length; i++) {
      const x = (i / (curve.length - 1)) * 2 - 1;
      curve[i] = Math.tanh(2.2 * x) / Math.tanh(2.2);
    }
    shape.curve = curve;
    const g = c.createGain();
    g.gain.value = 0.85;
    input.connect(hp).connect(lp).connect(shape).connect(g).connect(master!);
  } else if (ROOMS[name]) {
    const [secs, decay, wet] = ROOMS[name];
    const dry = c.createGain();
    dry.gain.value = 1 - wet * 0.5;
    const conv = c.createConvolver();
    conv.buffer = impulse(c, secs, decay);
    const w = c.createGain();
    w.gain.value = wet;
    input.connect(dry).connect(master!);
    input.connect(conv).connect(w).connect(master!);
  } else {
    input.connect(master!);
  }
  rooms.set(name, input);
  return input;
}

async function load(key: string): Promise<AudioBuffer | null> {
  try {
    const bytes = await voiceApi.clip(key);
    return await audio().decodeAudioData(bytes.slice(0));
  } catch (e) {
    set({ error: String(e) });
    return null;
  }
}

function wait(ms: number) {
  return new Promise((r) => setTimeout(r, ms));
}

async function run() {
  if (running) return;
  running = true;
  const gen = generation;
  try {
    while (queue.length > 0 && gen === generation) {
      const item = queue.shift()!;
      const u = item.utt;
      if (master) master.gain.value = u.volume;
      const rate = Math.pow(2, u.pitch / 1200);
      let next: Promise<AudioBuffer | null> | null = u.clips.length > 0 ? load(u.clips[0].key) : null;
      for (let i = 0; i < u.clips.length && gen === generation; i++) {
        const buf = await next;
        next = i + 1 < u.clips.length ? load(u.clips[i + 1].key) : null;
        if (gen !== generation) break;
        set({ speaking: true, who: u.who, speaker: u.speaker, text: u.clips[i].text, conv: item.conv, turn: item.turn });
        if (!buf) continue;
        const c = audio();
        const src = c.createBufferSource();
        src.buffer = buf;
        src.playbackRate.value = rate;
        src.connect(room(u.room));
        current = src;
        const length = (buf.duration / rate) * 1000;
        // The last sentence of a line that someone cuts into ends early.
        const cut = i === u.clips.length - 1 && queue[0]?.utt.cuts_in ? 280 : 0;
        await new Promise<void>((done) => {
          let over = false;
          const finish = () => {
            if (!over) {
              over = true;
              done();
            }
          };
          src.onended = finish;
          if (cut > 0) setTimeout(finish, Math.max(0, length - cut));
          src.start();
        });
        if (current === src && cut === 0) current = null;
        if (gen === generation && i < u.clips.length - 1) await wait(u.pause_ms);
      }
      if (gen === generation && queue.length > 0 && !queue[0].utt.cuts_in) await wait(Math.max(200, u.pause_ms));
    }
  } finally {
    running = false;
    if (gen === generation) set({ speaking: false, text: null, who: null, speaker: null, conv: null, turn: null });
    // A stop during the run may have left new lines waiting.
    if (queue.length > 0) run();
  }
}

/** Adds a line to the end of what is being said. */
export function speak(utt: Utterance, from?: { conv: number; turn: number }) {
  if (utt.clips.length === 0) return;
  audio();
  // A busy match can pile lines up: past a few waiting, the oldest go unheard
  // (the words stay on screen), so the voice keeps up with the game.
  if (queue.length >= 6) queue.splice(0, queue.length - 5);
  queue.push({ utt, conv: from?.conv ?? null, turn: from?.turn ?? null });
  set({ error: null });
  run();
}

/** Stops talking now and forgets what was waiting (the player cut in). */
export function stop() {
  generation++;
  queue = [];
  try {
    current?.stop();
  } catch {
    /* already stopped */
  }
  current = null;
  set({ speaking: false, text: null, who: null, speaker: null, conv: null, turn: null });
}

/** Whether the player's typing should cut the speaker off. */
let bargeIn = true;
export function noteSettings(u: Utterance) {
  bargeIn = u.barge_in;
}

/** The player started typing or sent a line. */
export function bargeInNow() {
  if (bargeIn && state.speaking) stop();
}

/** Reads the conversation lines from `from` onwards (the new ones). */
export async function speakTurns(conv: number, from: number, to: number) {
  for (let t = from; t < to; t++) {
    try {
      const u = await voiceApi.turn(conv, t);
      if (u) {
        noteSettings(u);
        speak(u, { conv, turn: t });
      }
    } catch {
      /* the words are on screen either way */
    }
  }
}

export function useVoice(): PlayState {
  const [s, setS] = useState(state);
  useEffect(() => {
    listeners.add(setS);
    return () => {
      listeners.delete(setS);
    };
  }, []);
  return s;
}
