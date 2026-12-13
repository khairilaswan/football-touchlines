# Match day on a shared GPU

The match simulation owns the ball, players, events and outcomes. It supplies
context to the existing conversation system, which can phrase a reply or
suggest a response for the game to validate. The simulation never waits on a
model to advance its physics. Changing graphics or model settings leaves the
[simulation rates](match-graphics.md#simulation-and-replay-timing) alone.

## Setting up live conversations

For the match controls, examples and offline tuning workflow, see
[Match conversations and decisions](match-conversations.md).

1. Open **Options → AI → Use a model on this PC**. If another server is found,
   select the game's built-in engine. Choose a career model and install it.
2. Under **Match day**, leave **Resource profile** on **Automatic** for a
   first run. **Keep the career model** works with one downloaded model.
3. To use a different model in live matches, pick it under **Live conversation
   model**, use **Download match model** if needed and save. That download
   leaves the career model selected. The career AI settings have the same
   controls.
4. Open **Resources** beside the camera during a match to check the target and
   running models. A model can briefly show as idle while the server starts.

No second model is required. Automatic chooses from installed files and never
downloads anything at kick-off. If an explicit choice is missing, the career
model stays selected. Turning AI off or choosing an external provider keeps
that choice. External servers manage their own models and memory.

## Automatic profiles

The following are planning targets for the built-in catalogue. They aren't
verified minimum system requirements. Existing career model choices take
precedence over first-run recommendations.

| Example PC | Profile | First-run suggestion | Live match | Context limit, career / live |
| --- | --- | --- | --- | --- |
| 8 GB RAM, 6 GB VRAM | Compact | 4B | Reuse 4B | 4,096 / 4,096 |
| 16 GB RAM, 8 GB VRAM | Balanced | 8B | Prefer installed 4B, otherwise keep 8B if no smaller model is installed | 8,192 / 4,096 |
| 24 GB RAM, 12 GB VRAM | Custom | Standard hardware recommendation | Keep career model unless overridden | Advanced setting |

Automatic chooses Compact below 12 GB RAM or 7 GB VRAM, including unknown
VRAM. It chooses Balanced on remaining PCs below 24 GB RAM or 11 GB VRAM.
When both RAM is below 12 GB and VRAM is below 4 GB or unknown, the automatic
live model ceiling drops to 1.7B. Compact limits models under 2B to 2,048
tokens. The app respects lower user context limits.

When the career model exceeds the live target, the managed profiles look for
the largest installed model up to that target. They use one local slot and
disable the separate background model. All local live profiles use one slot,
disable extended thinking and limit the reply to at most 512 tokens. CPU mode
uses at most four inference threads and leaves two logical CPUs free when
possible. Check available RAM before moving a model to the CPU.

## What happens during a match

- The app finishes outstanding model requests before switching servers. It
  reuses a matching local process or releases it before starting the new one.
  Warm-up runs separately from simulation. Live conversations stay enabled
  when switching between 3D and 2D.
- Background posts use game text. Local picture generation waits. Compact also
  pauses the local speech server if microphone input is disabled.
- A full 3D replay releases the local language model. On leaving the match
  or 3D replay, career settings take effect again. If the career model needs
  reloading, the next request starts it.

## Graphics and measurements

Compact and Balanced estimate free room by subtracting the target model's
catalogue VRAM requirement from detected VRAM when using GPU layers. The
estimate assumes 4 GB if VRAM is unknown. Below 3 GB remaining or 10 GB
system RAM, the ceiling is Low. Otherwise Compact or less than 5 GB remaining
caps detail at Medium. The remaining managed cases allow High. A lower
saved choice always wins. Custom keeps manual graphics settings.

Two consecutive readings 12 seconds apart below 384 MiB free VRAM or 600 MiB
available RAM reduce detail to Low for the rest of the session. The original
preference stays saved. Free VRAM is available through supported NVIDIA tools
or Linux DRM counters. Missing readings appear as **Unavailable** and do not
trigger a reduction.

The **Resources** panel reports memory, active requests, failures, last
request duration and generation speed when available. In 3D it also shows
frame rate, 95th-percentile frame time, drawing work and resolution. Developer
Studio's benchmark page includes the same desktop diagnostics.

Before advertising a minimum spec, run both example PCs through a cold start,
a full live match with repeated staff and player conversations, replay seeking
and a return to career. Repeat with one and two installed models. Record peak
RAM and VRAM, frame times, conversation latency, failures and whether memory
returns after each switch. Check older saves and repeat the same seed in 2D
and 3D without manager interventions.
