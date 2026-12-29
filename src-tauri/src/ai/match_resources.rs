//! Keep lifecycle changes exclusive with outstanding conversation requests.
use super::*;
use tauri::Manager;

#[derive(Default, Clone, Serialize)]
pub(super) struct Timings {
    requests: u32,
    failures: u32,
    cached: u32,
    last_ms: u64,
    tokens_per_sec: Option<f32>,
}

impl Timings {
    pub(super) fn observe(&mut self, elapsed: std::time::Duration, result: &Result<fsw_ai::Completion, String>) {
        self.requests += 1;
        self.last_ms = elapsed.as_millis() as u64;
        self.tokens_per_sec = None;
        match result {
            Ok(c) => {
                self.cached += u32::from(c.cached);
                if !c.cached {
                    self.tokens_per_sec = c.tokens_per_sec;
                }
            }
            Err(_) => self.failures += 1,
        }
    }
}

impl AiState {
    pub(crate) fn in_match(&self) -> bool {
        *self.stage.lock().unwrap() != Stage::Career
    }

    pub(crate) fn effective(&self) -> AiConfig {
        let cfg = self.config();
        if cfg.mode != Mode::Local {
            return cfg;
        }
        let stage = *self.stage.lock().unwrap();
        let files = Local::new(&self.dir);
        resources::plan(&cfg, &self.hardware(), &self.catalogue, stage, |id| {
            self.catalogue.model(id).is_some_and(|m| files.model_path(m).is_file())
        })
    }
}

#[derive(Serialize)]
pub struct Allocation {
    profile: Profile,
    stage: Stage,
    mode: Mode,
    model: Option<String>,
    context: u32,
    slots: u32,
    gpu_layers: u32,
    quality: &'static str,
}

fn allocation(ai: &AiState, cfg: &AiConfig, stage: Stage) -> Allocation {
    let hw = ai.hardware();
    let profile = cfg.profile.resolve(&hw);
    let model = (cfg.mode == Mode::Local && stage != Stage::Replay).then(|| cfg.local_model.clone()).flatten();
    let reserve = if cfg.gpu_layers == 0 {
        0.0
    } else {
        model
            .as_deref()
            .and_then(|id| ai.catalogue.model(id))
            .map_or(0., |m| resources::estimate_vram_gb(m, cfg.context, cfg.engine_slots(), cfg.advanced.kv_quant).max(m.min_vram_gb))
    };
    let quality = profile.quality(&hw, reserve);
    Allocation {
        profile,
        stage,
        mode: cfg.mode,
        model,
        context: cfg.context,
        slots: cfg.engine_slots(),
        gpu_layers: cfg.gpu_layers,
        quality,
    }
}

#[tauri::command(async)]
pub async fn ai_match_stage(app: tauri::AppHandle, ai: State<'_, AiState>, stage: Stage) -> Result<Allocation, String> {
    let _exclusive = ai.allocation.write().await;
    *ai.stage.lock().unwrap() = stage;
    let cfg = ai.effective();
    let plan = allocation(&ai, &cfg, stage);
    ai.small.lock().await.stop().await;
    let mut server = ai.local.lock().await;
    if !plan.model.as_deref().is_some_and(|id| server.matches_with(id, cfg.gpu_layers, cfg.context, cfg.engine_slots(), cfg.threads, cfg.advanced.kv_quant)) {
        server.stop().await;
    }
    drop(server);
    if stage == Stage::Career {
        ai.paused_voice.lock().unwrap().take();
    } else {
        if stage == Stage::Live {
            *ai.timings.lock().unwrap() = Timings::default();
        }
        app.state::<crate::portraits::PortraitState>().server.lock().await.stop().await;
        let voice = app.state::<crate::voice::VoiceState>();
        // Preserve microphone input. Speech-only configurations on smaller
        // machines can free the local voice server during the match.
        if plan.profile == Profile::Compact && !voice.config().voice_input && ai.paused_voice.lock().unwrap().is_none() {
            let pause = voice.pause_for_picture().await;
            *ai.paused_voice.lock().unwrap() = Some(pause);
        }
    }
    // Loading happens outside the UI and off the simulation thread. A first
    // question during warm-up will reuse the server through the same mutex.
    if plan.model.is_some() && stage == Stage::Live {
        tauri::async_runtime::spawn(async move {
            let ai = app.state::<AiState>();
            let _guard = ai.allocation.read().await;
            if *ai.stage.lock().unwrap() == Stage::Live && !ai.resting() {
                let _ = ensure_local(&ai, &ai.effective()).await;
            }
        });
    }
    Ok(plan)
}

#[derive(Serialize)]
pub struct Resources {
    allocation: Allocation,
    loaded: Option<String>,
    pending: usize,
    free_ram_mib: Option<u64>,
    free_vram_mib: Option<u64>,
    timings: Timings,
}

#[tauri::command(async)]
pub async fn ai_resources(ai: State<'_, AiState>) -> Result<Resources, String> {
    let hw = ai.hardware();
    let (free_ram_mib, free_vram_mib) =
        tauri::async_runtime::spawn_blocking(move || hardware::available(&hw)).await.map_err(|e| e.to_string())?;
    let stage = *ai.stage.lock().unwrap();
    let allocation = allocation(&ai, &ai.effective(), stage);
    let loaded = ai.local.try_lock().ok().and_then(|mut local| local.status(&ai.catalogue).model);
    Ok(Resources {
        allocation,
        loaded,
        pending: ai.gateway.in_flight(),
        free_ram_mib,
        free_vram_mib,
        timings: ai.timings.lock().unwrap().clone(),
    })
}
