//! The player's AI settings, saved as JSON in the app's config folder.
//! API keys are never stored here (see [`crate::keys`]).

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Classic text: templates only.
    #[default]
    Off,
    /// The built-in llama.cpp server with a downloaded model.
    Local,
    /// An online provider, or a local server the player runs (Ollama, LM Studio).
    Api,
}

/// How much the game leans on the language model when it is on. The rules
/// decide everything either way; this only sets how much gets worded by the
/// model and how big the prompts are.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Intensity {
    /// Fewest tokens: the model words the main line only; colour comes from templates.
    Low,
    /// The model words replies, asides, reporters' reactions and the next day's headlines.
    #[default]
    Normal,
    /// Everything in Normal with bigger prompts (more facts and memory) and extra colour.
    Rich,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiConfig {
    pub mode: Mode,
    /// How much the model is used (see [`Intensity`]).
    pub intensity: Intensity,
    /// Set once the first-run wizard has been answered.
    pub wizard_done: bool,
    /// Built-in local runtime.
    pub local_model: Option<String>,
    pub profile: crate::resources::Profile,
    /// None chooses automatically, "same" keeps the career model.
    pub match_model: Option<String>,
    pub match_device: crate::resources::Device,
    /// Layers offloaded to the GPU (99 = all).
    pub gpu_layers: u32,
    /// CPU threads for local llama-server (None = auto).
    #[serde(default)]
    pub threads: Option<u32>,
    /// Tokens the built-in engine holds for each request it answers at once.
    pub context: u32,
    /// Set once older settings files have had their context raised to
    /// [`DEFAULT_CONTEXT`] (an 8K window was too small for the AI-led chats).
    #[serde(default)]
    pub context_raised: bool,
    /// Provider id from the catalogue.
    pub provider: String,
    pub base_url: Option<String>,
    pub quick_model: String,
    pub big_model: String,
    /// Token caps; None means no cap.
    pub session_cap: Option<u64>,
    pub season_cap: Option<u64>,
    pub timeout_secs: u64,
    /// Settings for players who want to tune the model.
    pub advanced: Advanced,
    /// Rest the AI while the image studio draws a picture on this PC, so
    /// the two do not fight over the graphics card. The game uses its
    /// classic replies meanwhile. On unless the player turns it off.
    pub rest_while_drawing: bool,
    /// Requests answered at once. The built-in engine is started with this
    /// many slots and answers them as one batch.
    pub parallel: u32,
    /// A small, fast local model for short posts and reactions (a model id
    /// from the catalogue); the main model keeps the real conversations.
    /// None: the main model does everything.
    pub small_model: Option<String>,
    /// Background words (posts, reactions) use the written templates when
    /// the AI is busy or this PC is too weak, so the game never waits.
    pub templates_when_busy: bool,
}

/// Fine tuning, shown under Advanced. Defaults leave the requests as they were.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Advanced {
    /// Let the model reason before it answers (slower, uses more tokens).
    pub thinking: bool,
    /// How hard the model works: "low", "medium", "high" (empty: the game picks).
    pub effort: String,
    /// Longest reply, in tokens (None: the game's default).
    pub max_reply_tokens: Option<u32>,
    /// Sampling for OpenAI-compatible and local models. Claude models ignore these.
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    /// Extra instructions added to every prompt (tone, language, style).
    pub system_prompt: String,
    /// Earlier lines of a conversation sent with each message (None: all).
    pub history_turns: Option<u32>,
    /// Reuse answers to identical prompts.
    pub cache: bool,
    /// Use Flash Attention and Q8_0 KV-cache quantization on the built-in local
    /// engine (cuts KV VRAM roughly in half; disable if a driver dislikes it).
    #[serde(default = "default_true")]
    pub kv_quant: bool,
}

fn default_true() -> bool {
    true
}

impl Default for Advanced {
    fn default() -> Self {
        Advanced {
            thinking: false,
            effort: String::new(),
            max_reply_tokens: None,
            temperature: None,
            top_p: None,
            system_prompt: String::new(),
            history_turns: None,
            cache: true,
            kv_quant: true,
        }
    }
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig {
            mode: Mode::Off,
            intensity: Intensity::Normal,
            wizard_done: false,
            local_model: None,
            profile: Default::default(),
            match_model: None,
            match_device: Default::default(),
            gpu_layers: 99,
            threads: None,
            context: DEFAULT_CONTEXT,
            context_raised: true,
            provider: "anthropic".into(),
            base_url: None,
            quick_model: "claude-haiku-5-5".into(),
            big_model: "claude-sonnet-5-5".into(),
            session_cap: None,
            season_cap: Some(2_000_000),
            timeout_secs: 30,
            advanced: Advanced::default(),
            rest_while_drawing: true,
            parallel: 4,
            small_model: None,
            templates_when_busy: true,
        }
    }
}

/// The built-in engine's context for each request (Khai, 2026-11-22: room
/// for the long AI-led prompts, with plenty of headroom).
pub const DEFAULT_CONTEXT: u32 = 20480;

/// Most tokens the built-in engine holds across all its slots. Each slot
/// needs memory for its whole context, so a big context means fewer
/// requests answered at once (see [`AiConfig::engine_slots`]).
pub const MAX_TOTAL_CONTEXT: u32 = 40960;

impl AiConfig {
    /// Requests the built-in engine answers at once: the Parallel setting,
    /// fewer when the context is so big that all of them would not fit in
    /// [`MAX_TOTAL_CONTEXT`].
    pub fn engine_slots(&self) -> u32 {
        let fit = (MAX_TOTAL_CONTEXT / self.context.max(1)).max(1);
        self.parallel.clamp(1, 16).min(fit)
    }

    /// Whether the model runs on this PC (the built-in engine, or Ollama,
    /// LM Studio or another server at a local address), so it shares the
    /// graphics card with the image engine.
    pub fn runs_here(&self) -> bool {
        match self.mode {
            Mode::Off => false,
            Mode::Local => true,
            Mode::Api => {
                let url = self.base_url.as_deref().unwrap_or("").to_ascii_lowercase();
                matches!(self.provider.as_str(), "ollama" | "lmstudio") || ["://localhost", "://127.", "://[::1]", "://0.0.0.0"].iter().any(|h| url.contains(h))
            }
        }
    }

    pub fn load(dir: &Path) -> AiConfig {
        let mut c: AiConfig = std::fs::read_to_string(dir.join("ai.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        c.raise_context();
        c
    }

    /// Older settings files had a 4K or 8K context, too small for the
    /// AI-led prompts: raise it once. A smaller size picked after that stays.
    pub fn raise_context(&mut self) {
        if !self.context_raised {
            self.context = self.context.max(DEFAULT_CONTEXT);
            self.context_raised = true;
        }
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("ai.json"), serde_json::to_string_pretty(self).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_get_the_bigger_context_once() {
        let mut old: AiConfig = serde_json::from_str(r#"{"mode":"local","context":8192}"#).unwrap();
        old.raise_context();
        assert_eq!(old.context, DEFAULT_CONTEXT);
        assert_eq!(old.engine_slots(), 2);
        // A smaller size picked later is kept.
        old.context = 8192;
        old.raise_context();
        assert_eq!(old.context, 8192);
        assert_eq!(old.engine_slots(), 4);
        assert_eq!(AiConfig::default().context, DEFAULT_CONTEXT);
    }

    #[test]
    fn rests_for_pictures_by_default_when_the_model_is_on_this_pc() {
        // Older settings files without the field get it switched on.
        let old: AiConfig = serde_json::from_str(r#"{"mode":"local"}"#).unwrap();
        assert!(old.rest_while_drawing && old.runs_here());
        let mut c = AiConfig { mode: Mode::Api, provider: "anthropic".into(), ..AiConfig::default() };
        assert!(!c.runs_here());
        c.provider = "ollama".into();
        assert!(c.runs_here());
        c.provider = "custom".into();
        c.base_url = Some("http://127.0.0.1:8080/v1".into());
        assert!(c.runs_here());
        assert!(!AiConfig::default().runs_here());
    }
}
