import { useEffect, useState } from "react";
import { matchMeter, previewAttendance, previewLoad, previewMatchSound, previewSupporters, stopMatchPreview } from "../voice/crowd";
import { cacheLimit, sourceLimit, type MatchMeter } from "../voice/matchMix";
import { effects } from "../voice/pitchSounds";
import { styleFor } from "../voice/supporters";

const tests = {
  Attendance: [
    { name: "400 spectators", play: () => previewAttendance(400, styleFor("ENG")) },
    { name: "20,000 spectators", play: () => previewAttendance(20000, styleFor("ENG")) },
  ],
  Contact: ["Touch", "Pass", "Drive"].map((name) => ({
    name,
    play: () =>
      previewMatchSound(
        "sfx_kick",
        effects.sfx_kick.findIndex((t) => t.name.startsWith(name + " ")),
      ),
  })),
  Supporters: ["ENG", "ITA", "BRA"].map((code) => {
    const style = styleFor(code);
    return { name: style.name, play: () => previewSupporters(style) };
  }),
};
type Test = keyof typeof tests;

function Meters({ blind }: { blind: boolean }) {
  const [sample, setSample] = useState<MatchMeter>();
  useEffect(() => {
    const timer = window.setInterval(() => setSample(matchMeter()), 125);
    return () => window.clearInterval(timer);
  }, []);
  if (blind) return <p className="muted small">Meters hidden until you answer.</p>;
  if (!sample) return <p className="muted small">Play a preview to measure levels and source use.</p>;
  const { peak, rms, reduction, sources, highWater, dropped, decodedBytes, pending } = sample;
  return (
    <div className="small" style={{ display: "grid", gap: 6, margin: "12px 0", fontVariantNumeric: "tabular-nums" }}>
      <meter style={{ width: "100%" }} aria-label="Stereo peak in dBFS" min={-60} max={0} value={Math.max(-60, peak)} />
      <div>
        Peak {peak.toFixed(1)} dBFS · RMS {rms.toFixed(1)} dBFS · Compression {reduction.toFixed(1)} dB
      </div>
      <div>
        Active and scheduled {sources}/{sourceLimit} · Highest {highWater} · Dropped {dropped} · Decoded cache{" "}
        {(decodedBytes / 1048576).toFixed(1)}/{cacheLimit / 1048576} MiB · Loading {pending}
      </div>
    </div>
  );
}

export default function MatchAudioLab({ customKick }: { customKick: boolean }) {
  const [round, setRound] = useState<{ test: Test; index: number; guess?: number }>();
  const [score, setScore] = useState({ hits: 0, total: 0 });
  const blind = !!round && round.guess === undefined;
  function start(test: Test) {
    const pool = tests[test];
    const index = Math.floor(Math.random() * pool.length);
    setRound({ test, index });
    pool[index].play();
  }
  function answer(guess: number) {
    if (!round || !blind) return;
    stopMatchPreview();
    setScore(({ hits, total }) => ({ hits: hits + Number(guess === round.index), total: total + 1 }));
    setRound({ ...round, guess });
  }
  return (
    <section className="card" style={{ padding: 14 }}>
      <div className="spread" style={{ flexWrap: "wrap", gap: 8 }}>
        <h3 style={{ margin: 0 }}>Listening tests</h3>
        <span className="small" aria-live="polite">
          {score.hits} correct out of {score.total}
        </span>
      </div>
      <p className="muted small">
        Start a blind test, then choose what you heard. Tests use your current mix. The load test overlaps two crowds, pitch sounds and the
        final whistle.
      </p>
      <div className="row tight" style={{ flexWrap: "wrap" }}>
        {(Object.keys(tests) as Test[]).map((test) => (
          <button
            key={test}
            className="secondary small"
            type="button"
            disabled={test === "Contact" && customKick}
            onClick={() => start(test)}
          >
            Test {test.toLowerCase()}
          </button>
        ))}
        <button
          className="secondary small"
          type="button"
          onClick={() => {
            setRound(undefined);
            previewLoad();
          }}
        >
          Run load test
        </button>
        <button
          className="secondary small"
          type="button"
          onClick={() => {
            setRound(undefined);
            stopMatchPreview();
          }}
        >
          Stop test
        </button>
      </div>
      {customKick && <p className="muted small">Restore built-in ball contacts to compare the three strikes.</p>}
      {round && (
        <div className="row tight" style={{ flexWrap: "wrap", marginTop: 10 }}>
          {blind ? (
            <>
              <button className="secondary small" type="button" onClick={() => tests[round.test][round.index].play()}>
                Listen again
              </button>
              {tests[round.test].map(({ name }, i) => (
                <button className="secondary small" type="button" key={name} onClick={() => answer(i)}>
                  {name}
                </button>
              ))}
            </>
          ) : (
            <span role="status">
              {round.guess === round.index ? "Correct." : "The answer was"} {tests[round.test][round.index].name}.
            </span>
          )}
        </div>
      )}
      <Meters blind={blind} />
    </section>
  );
}
