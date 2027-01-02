import { calls } from "../../../../voice/fieldAudio";
import { getSlotConfig, loadMatchSoundConfig, type MatchSoundConfig } from "../../../../voice/matchSoundConfig";
import type { Activity, Mood } from "./roomLife";
import { latch, progress } from "./arrival";

export function roomLevels(mood: Mood, attendance: number, volume: number, muted: boolean, cfg: MatchSoundConfig) {
  const { mix } = cfg, ambient = getSlotConfig(cfg, "ambient");
  const master = muted ? 0 : Math.min(1, volume * mix.masterGain);
  const size = Math.min(1, Math.sqrt(Math.max(0, attendance) / 24000));
  const quiet = mood === "crushed" ? 0.11 : mood === "hurt" ? 0.29 : 1;
  return {
    crowd: ambient.muted ? 0 : master * ambient.volume * mix.ambientGain * size * (mood === "wild" ? 0.64 : 0.29),
    conversation: master * quiet * mix.environmentGain * (mood === "prepare" ? 0.33 : 0.24),
    voices: master * mix.voiceGain,
    effects: master * mix.sfxGain,
    duck: Math.max(0.05, 0.35 - 0.3 * mix.ducking),
  };
}

interface Actor {
  sitter: {
    part: { activity: Activity; seed: number };
    motion: { w: number; breath: number };
    hips: { x: number };
  };
}

export function roomAudio(mood: Mood, attendance: number, actors: Actor[], signal: AbortSignal) {
  // An unavailable or disabled audio device must never close the room.
  if (typeof AudioContext === "undefined" || signal.aborted) return;
  let ctx: AudioContext;
  try {
    ctx = new AudioContext();
  } catch {
    return;
  }
  signal.addEventListener("abort", () => void ctx.close().catch(() => {}), { once: true });
  const resume = () => {
    if (ctx.state === "suspended") void ctx.resume().catch(() => {});
  };
  window.addEventListener("pointerdown", resume, { signal });
  window.addEventListener("keydown", resume, { signal });
  resume();
  const bus = ctx.createGain();
  document.addEventListener("visibilitychange", () => {
    bus.gain.setTargetAtTime(document.hidden ? 0 : quiet ? duck : 1, ctx.currentTime, 0.05);
  }, { signal });
  bus.connect(ctx.destination);
  const inside = ctx.createGain(), tunnel = ctx.createBiquadFilter();
  inside.connect(bus);
  tunnel.type = "lowpass";
  tunnel.connect(bus);
  const gain = (destination: AudioNode = inside) => {
    const g = ctx.createGain();
    g.connect(destination);
    return g;
  };
  const crowd = gain(), voices = gain(), effects = gain(), chatter = gain();
  const stands = gain(tunnel), hall = gain(bus);
  let last = -10, duck = 0.2, active = false;
  function levels() {
    const raw = localStorage.getItem("fsw.crowd.vol"), vol = Number(raw);
    const volume = raw?.trim() && vol >= 0 && vol <= 1 ? vol : 0.6;
    const level = roomLevels(mood, attendance, volume, localStorage.getItem("fsw.crowd.muted") === "1", loadMatchSoundConfig());
    const set = (g: GainNode, value: number) => g.gain.setTargetAtTime(value, ctx.currentTime, 0.045);
    set(crowd, level.crowd);
    set(stands, level.crowd);
    set(hall, level.effects);
    set(voices, level.voices);
    set(effects, level.effects);
    set(chatter, level.conversation);
    duck = level.duck;
    active = level.crowd + level.effects + level.voices + level.conversation > 0;
  }
  levels();
  window.addEventListener("fsw-match-sound-changed", levels, { signal });

  // Reuse the installed match banks. No network, speech generation or new music during a talk.
  const samples = new Map<string, AudioBuffer>();
  async function load(name: string) {
    for (const ext of ["ogg", "mp3"]) {
      if (signal.aborted) return;
      try {
        const folder = name === "applause" ? "crowd" : "match";
        const res = await fetch("/audio/" + folder + "/" + name + "." + ext, { signal });
        if (!res.ok) continue;
        const buf = await ctx.decodeAudioData(await res.arrayBuffer());
        if (!signal.aborted) samples.set(name, buf);
        return;
      } catch {
        // A platform may only decode one of the two formats.
      }
    }
  }
  function play(name: string, output: GainNode, offset: number, length: number, amount: number, pan = 0, low = 8200, loop = false) {
    const sample = samples.get(name);
    if (!sample) return;
    const src = ctx.createBufferSource(), filter = ctx.createBiquadFilter(), g = ctx.createGain(), p = ctx.createStereoPanner();
    src.buffer = sample;
    src.loop = loop;
    src.loopStart = offset;
    src.loopEnd = offset + length;
    src.playbackRate.value = loop ? 0.94 : 0.95 + 0.105 * Math.random();
    filter.type = "lowpass";
    filter.frequency.value = low;
    p.pan.value = pan;
    const t = ctx.currentTime;
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(amount, t + (loop ? 0.55 : 0.012));
    src.connect(filter).connect(g).connect(p).connect(output);
    if (loop) src.start(t, offset);
    else {
      const end = t + length / src.playbackRate.value;
      g.gain.setValueAtTime(amount, end - Math.min(0.16, length * 0.27));
      g.gain.linearRampToValueAtTime(0, end);
      src.start(t, offset, length);
    }
  }
  // Short filtered noise for fabric and palms. A falling air pocket gives the bottle its glug.
  const noise = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * 0.5), ctx.sampleRate);
  const data = noise.getChannelData(0);
  for (let i = 0; i < data.length; i++) data[i] = 2 * Math.random() - 1;
  function foley(pan: number, kind: "drink" | "clap" | "cloth" | "studs" | "step" | "latch") {
    const walking = kind === "step" || kind === "latch";
    const n = kind === "drink" ? 3 : kind === "cloth" ? 1 : 2;
    for (let i = 0; i < n; i++) {
      const wet = kind === "drink", cloth = kind === "cloth";
      const t = ctx.currentTime + i * (wet ? 0.18 : kind === "clap" ? 0.038 : kind === "step" ? 0.052 : 0.115);
      const dt = wet ? 0.115 : cloth ? 0.34 : 0.082;
      const g = ctx.createGain(), p = ctx.createStereoPanner();
      p.pan.value = pan;
      g.connect(p).connect(walking ? hall : effects);
      g.gain.setValueAtTime(0, t);
      g.gain.linearRampToValueAtTime((wet ? 0.057 : cloth ? 0.055 : kind === "clap" ? 0.41 : kind === "latch" ? 0.76 : 0.22) / (1 + i * 0.6), t + (cloth ? 0.082 : 0.004));
      g.gain.exponentialRampToValueAtTime(0.0001, t + dt);
      if (wet) {
        const air = ctx.createOscillator();
        air.frequency.setValueAtTime(530 + Math.random() * 150, t);
        air.frequency.exponentialRampToValueAtTime(205 + Math.random() * 55, t + dt);
        air.connect(g);
        air.start(t);
        air.stop(t + dt);
      } else {
        const src = ctx.createBufferSource(), filter = ctx.createBiquadFilter();
        src.buffer = noise;
        filter.type = "bandpass";
        const hz = kind === "latch" ? (i ? 1800 : 145) : kind === "step" ? (i ? 1240 : 316) :
          cloth ? 2450 : kind === "clap" ? 1240 : 610;
        filter.frequency.value = hz * (0.8 + Math.random() * 0.55);
        filter.Q.value = cloth ? 0.65 : 1.6;
        src.connect(filter).connect(g);
        src.start(t, Math.random() * 0.13, dt);
      }
    }
  }

  const breathers = actors.filter(({ sitter }) => sitter.motion.breath > 0.35);
  let loading = false, nextBreath = 0.4, breathIndex = 0, previous = 0, nextKit = 0.23;
  const gates = new Map<Actor, number>();
  let quiet = false, previousGain = -1;
  let entered = false, started = false, nextStep = 0.14, step = 0, shut = false, outside = 0, inHall = false;
  return (time: number, speaking: boolean, walkTime?: number) => {
    if (signal.aborted) return;
    const now = ctx.currentTime;
    if (now - last > 0.6) {
      levels();
      last = now;
    }
    const hush = speaking || document.hidden;
    quiet = hush;
    const volume = document.hidden ? 0 : speaking ? duck : 1;
    if (previousGain !== volume) {
      bus.gain.setTargetAtTime(volume, ctx.currentTime, hush ? 0.048 : 0.39);
      previousGain = volume;
    }
    if (!active || ctx.state !== "running") return;
    if (walkTime !== undefined) {
      inHall = true;
      const path = progress(walkTime);
      outside = path.outside;
      inside.gain.setTargetAtTime(path.inside, now, 0.065);
      tunnel.frequency.setTargetAtTime(195 + 4350 * outside ** 2, now, 0.058);
      tunnel.Q.value = 0.36;
      if (!hush && walkTime > nextStep && walkTime < latch - 0.24) {
        foley((step % 2 ? 0.31 : -0.25), "step");
        nextStep = walkTime + [0.23, 0.3, 0.16, 0.26][step++ % 4];
      }
      if (!shut && walkTime >= latch) {
        shut = true;
        if (!hush && walkTime < latch + 0.3) foley(0.54, "latch");
      }
    } else if (inHall) {
      inHall = false;
      inside.gain.setTargetAtTime(1, now, 0.06);
    }
    if (!entered && (walkTime === undefined || walkTime >= latch)) {
      entered = true;
      outside = 0;
      tunnel.disconnect();
    }
    if (!loading) {
      loading = true;
      if (walkTime !== undefined && attendance > 0 && !entered) {
        const boo = mood === "crushed";
        const name = boo ? "protest" : mood === "hurt" ? "groan" : "applause";
        void load(name).then(() => {
          if (!quiet && outside > 0.38) play(name, stands, boo ? 6.32 : 0.14, 3.87, 1.55, -0.19);
          samples.delete(name);
        });
      }
      if (attendance > 0) void load("murmur").then(() => {
        play("murmur", crowd, 0, 17.8, 1, 0, 480, true);
        if (!entered) play("murmur", stands, 5.7, 7.45, 0.91, 0.15, 5500);
      });
      void load("local").then(() => play("local", chatter, 0.2, 17.4, 1, -0.13, 1180, true));
      if (breathers.length) void load("touchline");
      if (mood === "wild") void load("eruption");
    }
    if (hush || !entered || (walkTime !== undefined && walkTime < latch + 0.55)) return;
    if (!started && mood === "wild" && samples.has("eruption")) {
      started = true;
      if (time < 3) play("eruption", voices, 0.23, 5, 0.54, 0.2, 2700);
    }
    const pan = (actor: Actor) => Math.max(-0.85, Math.min(0.85, actor.sitter.hips.x / 5.6));
    if (time > nextBreath && breathers.length && samples.has("touchline")) {
      const actor = breathers[breathIndex % breathers.length];
      const slot = calls.breath[breathIndex++ % calls.breath.length];
      play("touchline", voices, slot * 1.8, 1.75, 0.56 * actor.sitter.motion.breath, pan(actor));
      nextBreath = time + 2.6 + actor.sitter.part.seed * 2.9;
    }
    for (const actor of actors) {
      const { part, motion } = actor.sitter;
      if (motion.w < 0.62 || time < (gates.get(actor) ?? part.seed * 0.54)) continue;
      if (part.activity === "applaud" && time - previous > 0.105) {
        foley(pan(actor), "clap");
        previous = time;
        gates.set(actor, time + 0.39 + part.seed * 0.1);
      } else if (part.activity === "drink") {
        foley(pan(actor), "drink");
        gates.set(actor, time + 6);
      } else if (time > nextKit && ["pads", "wipe", "shirt", "boots", "stretch"].includes(part.activity)) {
        foley(pan(actor), part.activity === "boots" ? "studs" : "cloth");
        gates.set(actor, time + 6);
        nextKit = time + 1.1 + part.seed;
      }
    }
  };
}
