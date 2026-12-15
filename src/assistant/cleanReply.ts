/**
 * Sanitizes assistant reply text before display/TTS so accidental LLM raw JSON
 * envelopes (e.g. trailing `{"reply": ..., "command": null}`) or stray wrapping
 * quotes never leak into the chat bubble.
 */
export function cleanAssistantReply(raw: string): string {
  let text = raw.trim();
  if (!text) return "";

  // Strip fenced ```json ... ``` blocks that mirror the assistant JSON schema.
  text = text.replace(/```(?:json)?\s*\{[\s\S]*?"reply"\s*:[\s\S]*?\}\s*```/gi, "").trim();

  // Handle prose followed by a leaked JSON envelope OR a pure JSON envelope.
  for (let pass = 0; pass < 3; pass++) {
    const jsonIdx = text.search(/\{\s*"reply"\s*:/);
    if (jsonIdx < 0) break;
    const before = text.slice(0, jsonIdx).trim();
    const jsonPart = text.slice(jsonIdx).trim();
    if (before.length > 0) {
      text = before;
      break;
    }
    try {
      const parsed = JSON.parse(jsonPart) as { reply?: unknown };
      if (typeof parsed.reply === "string" && parsed.reply.trim()) {
        text = parsed.reply.trim();
        continue;
      }
    } catch {
      // Fallback: extract `"reply": "..."` if JSON is slightly malformed/truncated.
      const m = /^\{\s*"reply"\s*:\s*"((?:\\.|[^"\\])*)"/.exec(jsonPart);
      if (m) {
        try {
          text = JSON.parse(`"${m[1]}"`) as string;
          continue;
        } catch {
          text = m[1].replace(/\\"/g, '"').replace(/\\n/g, "\n").trim();
          continue;
        }
      }
    }
    break;
  }

  // Strip stray escaped or unbalanced outer quotes (e.g. `foo."` or `\"foo\"`).
  for (let pass = 0; pass < 3; pass++) {
    const t = text.trim();
    if (t.startsWith('\\"') && t.endsWith('\\"') && t.length >= 4) {
      text = t.slice(2, -2).trim();
      continue;
    }
    if (t.startsWith('"') && t.endsWith('"') && t.length >= 2) {
      text = t.slice(1, -1).trim();
      continue;
    }
    const quoteCount = (t.match(/"/g) ?? []).length;
    if (quoteCount === 1 && t.endsWith('"')) {
      text = t.slice(0, -1).trim();
      continue;
    }
    if (quoteCount === 1 && t.startsWith('"')) {
      text = t.slice(1).trim();
      continue;
    }
    text = t;
    break;
  }

  return text.trim();
}
