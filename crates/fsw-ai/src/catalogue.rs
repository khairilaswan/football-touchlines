//! The list of local models, llama.cpp builds and API providers. It ships
//! inside the app and can be replaced by an `ai-catalogue.json` in the app's
//! data folder, so models and prices can change without a new release.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

const BUILT_IN: &str = include_str!("../data/ai-catalogue.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Catalogue {
    pub version: u32,
    #[serde(default)]
    pub note: String,
    pub llama_cpp: LlamaCpp,
    pub models: Vec<LocalModel>,
    pub providers: Vec<Provider>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LlamaCpp {
    pub repo: String,
    pub fallback_tag: String,
    /// Release asset suffix by "os-arch".
    pub assets: BTreeMap<String, String>,
    /// CPU-only release asset suffix by "os-arch", used when no Vulkan ICD is present.
    #[serde(default)]
    pub cpu_assets: BTreeMap<String, String>,
    pub licence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LocalModel {
    pub id: String,
    pub name: String,
    pub licence: String,
    pub params_b: f64,
    pub file: String,
    pub url: String,
    pub size_gb: f64,
    /// Graphics memory to run fully on the GPU.
    pub min_vram_gb: f64,
    /// System memory to run on the CPU alone; None if too slow there.
    pub cpu_ram_gb: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// The Anthropic Messages API.
    Anthropic,
    /// Any OpenAI-compatible chat completions API.
    Openai,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub kind: ProviderKind,
    pub base_url: String,
    pub signup_url: String,
    pub quick_model: String,
    pub big_model: String,
    /// Model id to (input, output) dollars per million tokens.
    #[serde(default)]
    pub prices: BTreeMap<String, (f64, f64)>,
    pub needs_key: bool,
}

impl Catalogue {
    pub fn built_in() -> Catalogue {
        serde_json::from_str(BUILT_IN).expect("built-in AI catalogue is valid")
    }

    /// The catalogue from `dir/ai-catalogue.json` if present and valid,
    /// otherwise the built-in one.
    pub fn load(dir: &Path) -> Catalogue {
        std::fs::read_to_string(dir.join("ai-catalogue.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(Catalogue::built_in)
    }

    pub fn model(&self, id: &str) -> Option<&LocalModel> {
        self.models.iter().find(|m| m.id == id)
    }

    pub fn provider(&self, id: &str) -> Option<&Provider> {
        self.providers.iter().find(|p| p.id == id)
    }

    /// Rough cost of a season of chat, in dollars, if prices are known.
    /// Assumes about 300 short replies and 160 press or contract replies.
    pub fn season_cost(&self, provider: &str, quick: &str, big: &str) -> Option<f64> {
        let p = self.provider(provider)?;
        let (qi, qo) = *p.prices.get(quick)?;
        let (bi, bo) = *p.prices.get(big)?;
        let quick_cost = 300.0 * (600.0 * qi + 80.0 * qo) / 1e6;
        let big_cost = 160.0 * (650.0 * bi + 100.0 * bo) / 1e6;
        Some(quick_cost + big_cost)
    }

    pub fn price(&self, provider: &str, model: &str) -> Option<(f64, f64)> {
        self.provider(provider)?.prices.get(model).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_catalogue_parses_and_models_allow_commercial_use() {
        let c = Catalogue::built_in();
        assert!(c.models.len() >= 4);
        for m in &c.models {
            assert!(["Apache-2.0", "MIT"].contains(&m.licence.as_str()), "{} has licence {}", m.id, m.licence);
            assert!(m.url.ends_with(&m.file));
        }
        assert!(c.provider("anthropic").is_some());
        let cost = c.season_cost("anthropic", "claude-haiku-5-5", "claude-sonnet-5-5").unwrap();
        assert!(cost > 0.0 && cost < 5.0, "{cost}");
    }
}
