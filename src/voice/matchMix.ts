import type { MatchSoundMix } from "./matchSoundConfig";

// Includes deferred one-shots, weather loops and oscillator voices. Keep
// capacity for the referee, net and impacts when two sections respond.
export const sourceLimit = 64;
export const cacheLimit = 100 * 1024 * 1024;
export function bufferBytes(b: AudioBuffer) {
  return b.length * b.numberOfChannels * 4;
}
export function hasRoom(used: number, priority: "texture" | "action" | "whistle", count = 1) {
  return used + count <= sourceLimit - (priority === "texture" ? 20 : priority === "action" ? 12 : 0);
}
export function db(value: number) {
  return Math.max(-96, 20 * Math.log10(Math.max(1e-6, value)));
}
export function softCeiling(sample: number) {
  const a = Math.abs(sample);
  return a <= 0.74 ? sample : Math.sign(sample) * (0.74 + 0.2 * Math.tanh((a - 0.74) / 0.2));
}
export function dynamics(amount: number) {
  const t = Math.min(1, Math.max(0, amount));
  return { threshold: -9 - 16 * t, ratio: 1.3 + 3.7 * t, makeup: 1 + 0.58 * t };
}
export interface MatchMeter {
  sources: number;
  highWater: number;
  dropped: number;
  decodedBytes: number;
  pending: number;
  peak: number;
  rms: number;
  reduction: number;
}

/** Compression precedes the user's volume. Turning down the game must not
 * change what the dynamics processor decides is loud. */
export class MatchMix {
  readonly monitor: WaveShaperNode;
  readonly input: GainNode;
  readonly output: GainNode;
  readonly weather: GainNode;
  readonly voices: GainNode;
  readonly background: GainNode;
  private compressor: DynamicsCompressorNode;
  private makeup: GainNode;
  private meters: AnalyserNode[];
  private samples = new Float32Array(2048);
  private releaseAt = 0;
  constructor(
    private c: AudioContext,
    config: MatchSoundMix,
  ) {
    this.input = c.createGain();
    this.output = c.createGain();
    this.weather = c.createGain();
    this.voices = c.createGain();
    this.background = c.createGain();
    this.weather.connect(this.input);
    const rumble = c.createBiquadFilter();
    rumble.type = "highpass";
    rumble.frequency.value = 42;
    rumble.Q.value = -3;
    this.compressor = c.createDynamicsCompressor();
    this.compressor.attack.value = 0.006;
    this.compressor.release.value = 0.24;
    this.compressor.knee.value = 9;
    this.makeup = c.createGain();
    const limit = c.createWaveShaper();
    // -4..4 accommodates overlapping goals without hard clipping the curve input.
    const scale = c.createGain();
    scale.gain.value = 0.25;
    limit.curve = Float32Array.from({ length: 4097 }, (_, i) => softCeiling(i / 512 - 4));
    this.input.connect(rumble).connect(this.compressor).connect(this.makeup).connect(this.output).connect(scale).connect(limit);
    this.monitor = limit;
    limit.connect(c.destination);
    const split = c.createChannelSplitter(2);
    limit.connect(split);
    this.meters = [0, 1].map((channel) => {
      const analyser = c.createAnalyser();
      analyser.fftSize = this.samples.length;
      split.connect(analyser, channel);
      return analyser;
    });
    this.configure(config);
  }
  configure(cfg: MatchSoundMix) {
    const { threshold, ratio, makeup } = dynamics(cfg.compression);
    const now = this.c.currentTime;
    this.compressor.threshold.setTargetAtTime(threshold, now, 0.04);
    this.compressor.ratio.setTargetAtTime(ratio, now, 0.04);
    this.makeup.gain.setTargetAtTime(makeup, now, 0.04);
    this.weather.gain.setTargetAtTime(cfg.environmentGain, now, 0.04);
    this.voices.gain.setTargetAtTime(cfg.voiceGain, now, 0.04);
  }
  dialogue(speaking: boolean, voiceGain: number) {
    this.voices.gain.setTargetAtTime(speaking ? 0 : voiceGain, this.c.currentTime, speaking ? 0.045 : 0.2);
  }

  /** Short, shallow reductions in crowd level expose quiet details without
   * riding the pitch signal itself or cancelling the camera's gain changes. */
  focus(seconds: number, amount: number) {
    const now = this.c.currentTime;
    if (!amount || now + seconds < this.releaseAt) return;
    this.releaseAt = now + seconds;
    const gain = this.background.gain;
    gain.cancelScheduledValues(now);
    gain.setTargetAtTime(1 - Math.min(0.52, amount), now, 0.022);
    gain.setTargetAtTime(1, this.releaseAt, 0.19);
  }
  reset() {
    this.releaseAt = 0;
    this.background.gain.cancelScheduledValues(this.c.currentTime);
    this.background.gain.setTargetAtTime(1, this.c.currentTime, 0.03);
  }
  read() {
    let peak = 0,
      sum = 0;
    for (const meter of this.meters) {
      meter.getFloatTimeDomainData(this.samples);
      for (const s of this.samples) {
        peak = Math.max(peak, Math.abs(s));
        sum += s * s;
      }
    }
    return { peak: db(peak), rms: db(Math.sqrt(sum / (this.samples.length * 2))), reduction: -this.compressor.reduction };
  }
  dispose() {
    this.monitor.disconnect();
    this.input.disconnect();
    this.output.disconnect();
    this.weather.disconnect();
    this.voices.disconnect();
    this.background.disconnect();
    this.compressor.disconnect();
    this.makeup.disconnect();
  }
}

export class SourceBudget {
  private active = new Set<AudioScheduledSourceNode>();
  private highWater = 0;
  private dropped = 0;

  admit(priority: "texture" | "action" | "whistle", count = 1) {
    if (hasRoom(this.active.size, priority, count)) return true;
    this.dropped += count;
    return false;
  }

  track = (src: AudioScheduledSourceNode) => {
    this.active.add(src);
    this.highWater = Math.max(this.highWater, this.active.size);
    src.onended = () => this.active.delete(src);
  };

  stop(keepLoops = false) {
    for (const src of this.active) {
      if (keepLoops && "loop" in src && src.loop) continue;
      src.stop();
      this.active.delete(src);
    }
  }
  read() {
    return { sources: this.active.size, highWater: this.highWater, dropped: this.dropped };
  }
}
