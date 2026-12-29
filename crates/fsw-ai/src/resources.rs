//! Derive temporary local inference settings. Never persist a match plan,
//! download a model, or change the provider selected by the player.
use crate::{hardware::Hardware, AiConfig, Catalogue, Mode};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    #[default]
    Auto,
    Compact,
    Balanced,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    #[default]
    Auto,
    Cpu,
    Gpu,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Career,
    Live,
    Replay,
}

impl Profile {
    pub fn resolve(self, hw: &Hardware) -> Self {
        match self {
            Self::Auto if hw.ram_gb < 12.0 || hw.vram_gb.unwrap_or(0.0) < 7.0 => Self::Compact,
            Self::Auto if hw.ram_gb < 24.0 || hw.vram_gb.unwrap_or(0.0) < 11.0 => Self::Balanced,
            Self::Auto => Self::Custom,
            p => p,
        }
    }

    /// Estimate a ceiling before loading stadium textures. The live memory
    /// monitor can further lower the ceiling without changing this preference.
    pub fn quality(self, hw: &Hardware, reserve: f64) -> &'static str {
        let room = hw.vram_gb.unwrap_or(4.0) - reserve;
        match self.resolve(hw) {
            Self::Custom => "manual",
            _ if room < 3.0 || hw.ram_gb < 10.0 => "low",
            Self::Compact => "medium",
            _ if room < 5.0 => "medium",
            _ => "high",
        }
    }
}

/// Approximate KV-cache memory in GiB for `total_context` tokens (`context * slots`).
/// Matches GQA architectures in the catalogue (Qwen3 / Qwen3.5 / Qwen3.8):
/// FP16 KV is ~100–260 KiB/token; Q8_0 KV (`-fa on -ctk q8_0 -ctv q8_0`) is ~55% of FP16.
pub fn estimate_kv_gb(params_b: f64, total_context: u32, kv_quant: bool) -> f64 {
    let kib_per_tok_fp16 = (96.0 + 5.0 * params_b).clamp(100.0, 280.0);
    let scale = if kv_quant { 0.55 } else { 1.0 };
    (kib_per_tok_fp16 * scale * f64::from(total_context)) / (1024.0 * 1024.0)
}

/// Approximate total VRAM in GiB needed to run `m` on the GPU with `context`
/// per slot and `slots` parallel slots (weights + compute scratch + KV cache).
pub fn estimate_vram_gb(m: &crate::catalogue::LocalModel, context: u32, slots: u32, kv_quant: bool) -> f64 {
    let total_ctx = context.saturating_mul(slots.max(1));
    m.size_gb + 0.5 + estimate_kv_gb(m.params_b, total_ctx, kv_quant)
}

fn live_cap(hw: &Hardware) -> f64 {
    let vram = hw.vram_gb.unwrap_or_default();
    if vram < 4.0 && hw.ram_gb < 12.0 {
        1.7
    } else if vram >= 11.0 {
        8.0
    } else {
        4.0
    }
}

pub fn recommend<'a>(hw: &Hardware, cat: &'a Catalogue) -> Option<&'a crate::catalogue::LocalModel> {
    let cap = match Profile::Auto.resolve(hw) {
        Profile::Compact => live_cap(hw),
        Profile::Balanced => 8.0,
        _ => return crate::hardware::recommend(hw, cat),
    };
    cat.models
        .iter()
        .filter(|m| m.params_b <= cap && (hw.vram_gb.unwrap_or(0.0) >= m.min_vram_gb || m.cpu_ram_gb.is_some_and(|ram| hw.ram_gb >= ram)))
        .max_by(|a, b| a.params_b.total_cmp(&b.params_b))
}

pub fn plan(saved: &AiConfig, hw: &Hardware, cat: &Catalogue, stage: Stage, installed: impl Fn(&str) -> bool) -> AiConfig {
    let mut cfg = saved.clone();
    if cfg.mode != Mode::Local {
        return cfg;
    }
    let profile = cfg.profile.resolve(hw);
    let auto_managed = saved.profile != Profile::Custom;
    let live = stage == Stage::Live;
    let vram_headroom = if live { 2.5 } else { 0.8 };
    if live {
        let main = cfg.local_model.as_deref().and_then(|id| cat.model(id));
        let cap = live_cap(hw);
        let main_exceeds_live_vram = hw.vram_gb.is_some_and(|vram| {
            cfg.gpu_layers > 0
                && main.is_some_and(|m| estimate_vram_gb(m, 4096, 1, cfg.advanced.kv_quant) > (vram - vram_headroom).max(0.0))
        });
        let selected = match cfg.match_model.as_deref() {
            Some("same") => None,
            Some(id) => cat.model(id).filter(|m| installed(&m.id)),
            None if (profile != Profile::Custom || (auto_managed && main_exceeds_live_vram)) && main.is_some_and(|m| m.params_b > cap) => {
                cat.models.iter().filter(|m| m.params_b <= cap && installed(&m.id)).max_by(|a, b| a.params_b.total_cmp(&b.params_b))
            }
            None => None,
        };
        if let Some(m) = selected {
            cfg.local_model = Some(m.id.clone());
        }
    }
    if profile != Profile::Custom {
        cfg.parallel = 1;
        // Use the same launch parameters for a compact 4B setup so that
        // entering the match can reuse a warm career server.
        let model = cfg.local_model.as_deref().and_then(|id| cat.model(id));
        let limit = match profile {
            Profile::Compact if model.is_some_and(|m| m.params_b < 2.) => 2048,
            Profile::Compact => 4096,
            _ if live => 4096,
            _ => 8192,
        };
        cfg.context = cfg.context.min(limit);
        cfg.small_model = None;
    }
    if live {
        cfg.parallel = 1;
        cfg.advanced.thinking = false;
        cfg.advanced.max_reply_tokens = Some(cfg.advanced.max_reply_tokens.unwrap_or(400).min(512));
        match cfg.match_device {
            Device::Cpu => cfg.gpu_layers = 0,
            Device::Gpu => cfg.gpu_layers = 99,
            Device::Auto if !hw.unified && hw.vram_gb.is_some_and(|v| v < 3.0) && profile != Profile::Custom => cfg.gpu_layers = 0,
            Device::Auto => {}
        }
        if cfg.gpu_layers == 0 {
            let cores = std::thread::available_parallelism().map_or(2, usize::from) as u32;
            let cap = cores.saturating_sub(2).clamp(1, 4);
            cfg.threads = Some(cfg.threads.unwrap_or(cap).clamp(1, cap));
        }
    }
    // VRAM-aware KV-cache fitting for non-Custom profiles (including Auto on
    // 12-16 GB cards): reduce parallel slots first, then cap context so
    // weights + KV cache + compute scratch stay inside the card's VRAM.
    if auto_managed && cfg.gpu_layers > 0 {
        if let (Some(vram), Some(m)) = (hw.vram_gb, cfg.local_model.as_deref().and_then(|id| cat.model(id))) {
            let budget = (vram - vram_headroom).max(0.0);
            let kv_q = cfg.advanced.kv_quant;
            while cfg.engine_slots() > 1 && estimate_vram_gb(m, cfg.context, cfg.engine_slots(), kv_q) > budget {
                cfg.parallel = cfg.engine_slots().saturating_sub(1).max(1);
            }
            if estimate_vram_gb(m, cfg.context, cfg.engine_slots(), kv_q) > budget {
                let kv_budget = (budget - m.size_gb - 0.5).max(0.0);
                let per_1k = estimate_kv_gb(m.params_b, 1024, kv_q).max(1e-6);
                let fit_steps = (kv_budget / per_1k).floor() as u32;
                let floor_ctx = if m.params_b < 2.0 { 2048 } else { 4096 };
                let capped = (fit_steps * 1024).max(floor_ctx);
                cfg.context = cfg.context.min(capped);
            }
            // Disable the secondary small model on Auto when both models wouldn't
            // comfortably fit in VRAM together.
            if let Some(sm) = cfg.small_model.as_deref().and_then(|id| cat.model(id)) {
                let main_vram = estimate_vram_gb(m, cfg.context, cfg.engine_slots(), kv_q);
                let small_vram = estimate_vram_gb(sm, cfg.context.min(4096), 1, kv_q);
                if main_vram + small_vram > budget {
                    cfg.small_model = None;
                }
            }
        }
    }
    cfg
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hw(ram: f64, vram: f64) -> Hardware {
        Hardware { os: "windows".into(), arch: "x86_64".into(), gpu: None, ram_gb: ram, vram_gb: Some(vram), unified: false }
    }
    fn local() -> AiConfig {
        AiConfig { mode: Mode::Local, local_model: Some("qwen3-8b".into()), ..Default::default() }
    }
    #[test]
    fn recommendations_and_graphics_reserve() {
        let c = Catalogue::built_in();
        for (ram, vram, model) in [(7.7, 2., "qwen3-1.7b"), (7.7, 6., "qwen3-4b"), (15.8, 8., "qwen3-8b")] {
            assert_eq!(recommend(&hw(ram, vram), &c).unwrap().id, model);
        }
        assert_eq!(Profile::Auto.quality(&hw(8., 6.), 4.), "low");
        assert_eq!(Profile::Auto.quality(&hw(16., 8.), 4.), "medium");
        assert_eq!(Profile::Auto.quality(&hw(16., 8.), 6.), "low");
        assert_eq!(Profile::Custom.quality(&hw(8., 6.), 4.), "manual");
    }
    #[test]
    fn compact_profile_reuses_the_career_model() {
        let s = AiConfig { local_model: Some("qwen3-4b".into()), ..local() };
        let c = Catalogue::built_in();
        for stage in [Stage::Career, Stage::Live] {
            let cfg = plan(&s, &hw(8., 6.), &c, stage, |_| true);
            assert_eq!(cfg.local_model, s.local_model);
            assert_eq!((cfg.context, cfg.engine_slots(), cfg.gpu_layers), (4096, 1, 99));
        }
    }
    #[test]
    fn substitutes_only_an_installed_model_for_the_match() {
        let s = local();
        let c = Catalogue::built_in();
        let h = hw(16., 8.);
        let run = |stage, yes| plan(&s, &h, &c, stage, |_| yes);
        assert_eq!(run(Stage::Live, true).local_model.as_deref(), Some("qwen3-4b"));
        assert_eq!(run(Stage::Career, true).local_model, s.local_model);
        assert_eq!(run(Stage::Live, false).local_model, s.local_model);
        assert_eq!(run(Stage::Live, true).context, 4096);
        assert_eq!(run(Stage::Career, true).context, 8192);
        let missing = AiConfig { match_model: Some("qwen3-1.7b".into()), ..s };
        assert_eq!(plan(&missing, &h, &c, Stage::Live, |_| false).local_model, missing.local_model);
    }
    #[test]
    fn auto_caps_slots_and_context_on_12gb_and_16gb_cards() {
        let c = Catalogue::built_in();
        // 12 GB card with qwen3-14b (9.0 GB weights): must not allocate 40K KV cache.
        let s14 = AiConfig { local_model: Some("qwen3-14b".into()), ..local() };
        let career12 = plan(&s14, &hw(32., 12.), &c, Stage::Career, |_| true);
        assert_eq!(career12.engine_slots(), 1);
        assert!(career12.context < 20480, "12 GB card should cap context below 20K, got {}", career12.context);
        let live12 = plan(&s14, &hw(32., 12.), &c, Stage::Live, |_| true);
        assert_eq!(live12.local_model.as_deref(), Some("qwen3-8b"));

        // 16 GB card with qwen3.8-27b-q3 (13.4 GB weights): must cap slots to 1 and fit KV inside 16 GB.
        let s27 = AiConfig { local_model: Some("qwen3.8-27b-q3".into()), ..local() };
        let career16 = plan(&s27, &hw(64., 16.), &c, Stage::Career, |_| true);
        assert_eq!(career16.engine_slots(), 1);
        assert!(career16.context <= 12288, "16 GB card with 27B should cap context, got {}", career16.context);
        let live16 = plan(&s27, &hw(64., 16.), &c, Stage::Live, |_| true);
        assert_eq!(live16.local_model.as_deref(), Some("qwen3-8b"));

        // Explicit Custom profile keeps user-chosen context & parallel untouched in Career.
        let custom = AiConfig { profile: Profile::Custom, ..s14 };
        let c_career = plan(&custom, &hw(32., 12.), &c, Stage::Career, |_| true);
        assert_eq!(c_career.context, 20480);
        assert_eq!(c_career.engine_slots(), 2);
    }
    #[test]
    fn custom_choices_and_remote_providers_survive_transitions() {
        let h = hw(8., 6.);
        let c = Catalogue::built_in();
        let mut s = AiConfig { match_model: Some("qwen3-1.7b".into()), match_device: Device::Cpu, ..local() };
        let live = plan(&s, &h, &c, Stage::Live, |_| true);
        assert_eq!(live.local_model, s.match_model);
        assert_eq!(live.gpu_layers, 0);
        assert_eq!(live.context, 2048);
        assert!(live.threads.unwrap() <= 4);
        s.match_model = Some("same".into());
        assert_eq!(plan(&s, &h, &c, Stage::Live, |_| true).local_model, s.local_model);
        for mode in [Mode::Api, Mode::Off] {
            s.mode = mode;
            assert_eq!(plan(&s, &h, &c, Stage::Live, |_| true), s);
        }
    }
}
