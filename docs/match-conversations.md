# Match conversations and decisions

After kick-off, open **Talk** under the pitch in either match view. Select
someone, pick a suggestion or type a message, then press **Enter** or **Send**.
Suggestions fill the message box. To change the wording, edit it before sending.
**Ideas** shows follow-up suggestions. Play can continue while a reply is pending.

| Recipient | Try saying | What the game can do |
| --- | --- | --- |
| On the pitch | “How are your legs?” | Ground the answer in fitness, bookings and injury status |
| On the pitch | “Keep it simple” | Apply the existing individual passing instruction |
| On the pitch | “I believe in you” | Send encouragement, with a cooldown on repeated motivational talks |
| Substitute | “Go warm up” | Begin a warm-up without making a substitution |
| Staff | “How is our shape?” | Give advice based on the staff member’s observations |
| Referee or fourth official | “What did you see there?” | Record a public exchange under the existing discipline rules |
| Supporters | “Let’s hear you!” | Record the crowd interaction and its consequences |

Clear English phrases can issue a single supported instruction. Other examples
include “stay back”, “press more”, “shoot on sight” and “clear your orders”.
Questions, negation and conflicting instructions are treated conservatively.
Check the effect line after a reply. Use the existing tactics controls for
precise changes. The Bench, Around you and Touchline tabs remain available.

## How a turn works

- The game checks match presence, bans, eligibility and public cooldowns. It
  selects the recipient’s role, current observations, speaking habits and
  rapport. A direct conversation can include up to two memories involving
  this manager and one established fact that both people know.
- Only the last two turns with that person go into the new request. A player
  keeps the same thread when entering from the bench. The match keeps at most
  48 exchanges, shared across its threads. The manager can see their own
  conversations. Other recipients do not receive those transcripts.
- The game classifies the manager’s words and decides which reactions are
  plausible. The model supplies a spoken line and proposes one of those
  reactions. It has no command field. The engine checks the reply and applies
  the manager’s instruction using the regular match rules. An invalid reply,
  a timeout or disabled AI uses the game’s prepared response.
- Changes in the score, period, match session, a newer manager command or a
  delay beyond two simulated minutes can invalidate a turn. A recipient who
  is no longer available cannot receive the order. The match lock is released
  during inference.
- A private interaction can affect trust, respect and mood. Rapport,
  temperament, fatigue and earlier impressions influence the next reaction.
  At full time the game records one bounded impression per person in the
  career’s memory and relationship systems. It does not save the new tab’s
  private chat log. Public exchanges use the existing touchline record.

## Simulation

The same match simulation drives both views. Players near the ball scan for
outlets behind them at intervals shaped by vision, concentration, fatigue and
pressure. A remembered option fades with time and movement. Expected defensive
pressure at the destination affects pass choice. A tightly marked forward can
check and break across a marker’s shoulder depending on movement skills and
the defender’s anticipation. These decisions run without model calls.

## Compact model settings

The existing [match resource profile](match-resources.md) selects the model.
No extra download is required. The new Talk request disables thinking, asks
for at most 110 output tokens and has an eight-second deadline. A lower user
token cap still applies. The built-in server receives a JSON schema with the
allowed reactions. API providers retain their normal request format. Cache
keys separate different schemas, prompts and model settings. Normal provider
charges and data handling still apply if an external service is selected.

## Optional developer workflow

The following commands generate synthetic examples from two fictional
careers and check the reply format. Run from the repository root with Rust
and Python 3. The exporter uses game logic and never loads a save. In Windows
PowerShell 5, use UTF-8 output such as `| Set-Content -Encoding UTF8 turns.jsonl`.

```sh
cargo run -p fsw-core --example match_dialogue -- 2 > turns.jsonl
python tools/match_adapter.py turns.jsonl
```

These examples exercise the message contract. The built-in responses repeat
across fixtures, so review and diversify the lines before using them to judge
dialogue quality. Keep the schema, speaker and football facts intact.

A developer with a local Qwen3 1.7B or 4B Transformers checkpoint in safetensors
format, PyTorch, Transformers and PEFT can run an optional adaptation experiment.

```sh
python tools/match_adapter.py turns.jsonl --base ./local-qwen3 --output ./match-adapter
```

The trainer masks the context, learns only the assistant response and holds
out entire worlds. It writes a LoRA adapter only if mean reply loss improves
on held-out examples. Evaluate varied live interactions, factual errors and
latency separately before shipping weights. The output is a development
artifact. It does not replace a running model or load directly as a GGUF.
Training has separate hardware requirements from playing the game.
