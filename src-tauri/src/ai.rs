//! AI settings, the local engine and conversations. The game rules live in
//! `fsw_core::talk`; this file only moves prompts to the AI gateway and
//! replies back, falling back to template text on any failure.

use std::path::PathBuf;
use std::sync::Mutex;

use fsw_ai::hardware::{self, Hardware};
use fsw_ai::local::{Local, LocalStatus};
use fsw_ai::{keys, AiConfig, Catalogue, Gateway, Meter, Mode, Request};
use fsw_core::model::Id;
use fsw_core::talk::actions::{self, Action};
use fsw_core::talk::chat::{self, Approach, ConversationView, Kind, Opening};
use fsw_core::talk::facts::{self, Quadrants};
use fsw_core::talk::{self, relations, Rel, Who};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};

use super::{with_career, with_career_read, AppState};

use fsw_ai::resources::{self, Profile, Stage};
mod match_resources;
mod sideline;
pub use sideline::*;
use fsw_core::career::sideline::{note_private, Listener};
pub use match_resources::*;

pub struct AiState {
    pub(crate) allocation: tokio::sync::RwLock<()>,
    /// Coordinates `drawing()` unloading local engines against concurrent LLM calls
    /// without deadlocking `portraits::render()` (which holds `allocation.read()`).
    /// Lock order: `allocation` -> `drawing_rw` -> `local` / `small`.
    drawing_rw: tokio::sync::RwLock<()>,
    /// Serializes engine/model downloads without blocking `ai.local` status/shutdown.
    download_lock: tauri::async_runtime::Mutex<()>,
    stage: Mutex<Stage>,
    paused_voice: Mutex<Option<crate::voice::VoicePause>>,
    timings: Mutex<match_resources::Timings>,
    dir: PathBuf,
    gateway: Gateway,
    config: Mutex<AiConfig>,
    catalogue: Catalogue,
    hardware: Mutex<Option<Hardware>>,
    local: tauri::async_runtime::Mutex<Local>,
    /// The small model's engine for short posts and reactions (when chosen).
    small: tauri::async_runtime::Mutex<Local>,
    /// Pictures being drawn right now (the studio or the portrait queue).
    drawing: std::sync::atomic::AtomicUsize,
}

/// Held while a picture draws; the AI may answer again once it is dropped.
pub(crate) struct Drawing<'a>(&'a AiState);

impl Drop for Drawing<'_> {
    fn drop(&mut self) {
        self.0.drawing.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// What the AI says while it rests for a picture; callers fall back to the
/// classic replies.
pub(crate) const RESTING: &str = "the AI is resting while a picture is drawn";

impl AiState {
    pub fn new(dir: PathBuf) -> AiState {
        let local = Local::new(&dir);
        AiState {
            allocation: Default::default(),
            drawing_rw: Default::default(),
            download_lock: tauri::async_runtime::Mutex::new(()),
            stage: Default::default(),
            paused_voice: Default::default(),
            timings: Default::default(),
            gateway: Gateway::new(),
            config: Mutex::new(AiConfig::load(&dir)),
            catalogue: Catalogue::load(&dir),
            hardware: Mutex::new(None),
            local: tauri::async_runtime::Mutex::new(local),
            small: tauri::async_runtime::Mutex::new(Local::new(&dir)),
            drawing: std::sync::atomic::AtomicUsize::new(0),
            dir,
        }
    }

    /// Runs off the startup critical path: reaps any orphaned `llama-server`
    /// from an earlier crashed session (without touching anything launched by
    /// this session) and warms the hardware probe so first-screen queries never
    /// stall on GPU/registry detection.
    pub(crate) async fn background_init(&self) {
        let dir = self.dir.clone();
        {
            let local = self.local.lock().await;
            let small = self.small.lock().await;
            let mut keep = Vec::new();
            if let Some(pid) = local.pid() {
                keep.push(pid);
            }
            if let Some(pid) = small.pid() {
                keep.push(pid);
            }
            let _ = tokio::task::spawn_blocking(move || {
                Local::new(&dir).kill_strays_except(&keep);
            })
            .await;
        }
        let already_probed = self.hardware.lock().map(|h| h.is_some()).unwrap_or(false);
        if !already_probed {
            if let Ok(hw) = tokio::task::spawn_blocking(hardware::detect).await {
                if let Ok(mut slot) = self.hardware.lock() {
                    if slot.is_none() {
                        *slot = Some(hw);
                    }
                }
            }
        }
    }

    pub async fn shutdown(&self) {
        self.local.lock().await.stop().await;
        self.small.lock().await.stop().await;
    }

    /// Approximate VRAM (GiB) used by the configured local LLM(s) including
    /// KV-cache overhead. Returns 0 when AI is off, online, or CPU-only.
    pub(crate) fn estimated_vram_gb(&self) -> f64 {
        let cfg = self.effective();
        if cfg.mode != Mode::Local || cfg.gpu_layers == 0 {
            return 0.0;
        }
        let kv_q = cfg.advanced.kv_quant;
        let main_gb = cfg
            .local_model
            .as_deref()
            .and_then(|id| self.catalogue.model(id))
            .map(|m| resources::estimate_vram_gb(m, cfg.context, cfg.engine_slots(), kv_q))
            .unwrap_or(0.0);
        let small_gb = cfg
            .small_model
            .as_deref()
            .filter(|id| Some(*id) != cfg.local_model.as_deref())
            .and_then(|id| self.catalogue.model(id))
            .map(|m| resources::estimate_vram_gb(m, cfg.context.min(4096), cfg.engine_slots().min(2), kv_q))
            .unwrap_or(0.0);
        let hw = self.hardware();
        let small_on_gpu = small_gb > 0.0 && hw.vram_gb.is_none_or(|v| main_gb + small_gb <= (v - 0.8).max(0.0));
        if small_on_gpu {
            main_gb + small_gb
        } else {
            main_gb
        }
    }

    /// A picture starts drawing on this PC. With "rest while drawing" on and
    /// the model on this PC, the built-in engine is unloaded so the picture
    /// gets the whole graphics card; it loads again for the next question.
    pub(crate) async fn drawing(&self, here: bool) -> Option<Drawing<'_>> {
        if !here {
            return None;
        }
        // The voice comes first: a picture waits for a line being spoken.
        crate::voice::wait_for_voice(std::time::Duration::from_secs(20)).await;
        self.drawing.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Create the RAII guard immediately so cancelling during drain/stop still decrements `drawing`.
        let guard = Drawing(self);
        let cfg = self.config();
        if cfg.rest_while_drawing && cfg.mode == Mode::Local {
            // Taking turns: replies already being written finish first (a
            // few seconds at most), then acquire `drawing_rw.write()` so no
            // concurrent request can respawn `llama-server` mid-unload.
            self.gateway.drain(std::time::Duration::from_secs(8)).await;
            let _exclusive_draw = tokio::time::timeout(std::time::Duration::from_secs(4), self.drawing_rw.write()).await;
            self.local.lock().await.stop().await;
            self.small.lock().await.stop().await;
        }
        Some(guard)
    }

    /// The AI is resting while a picture draws.
    pub(crate) fn resting(&self) -> bool {
        let cfg = self.config();
        cfg.rest_while_drawing && cfg.runs_here() && self.drawing.load(std::sync::atomic::Ordering::SeqCst) > 0
    }

    pub(crate) fn config(&self) -> AiConfig {
        self.config.lock().map(|c| c.clone()).unwrap_or_default()
    }

    fn hardware(&self) -> Hardware {
        let mut h = self.hardware.lock().unwrap();
        h.get_or_insert_with(hardware::detect).clone()
    }
}

#[derive(Serialize)]
pub struct AiSettings {
    config: AiConfig,
    resolved_profile: Profile,
    catalogue: Catalogue,
    hardware: Hardware,
    recommended: Option<String>,
    local: LocalStatus,
    /// Masked keys by provider id, for those with one saved.
    keys: Vec<(String, String)>,
    meter: Meter,
    season_cost: Option<f64>,
}

async fn settings(ai: &AiState) -> AiSettings {
    let config = ai.config();
    let hardware = ai.hardware();
    let resolved_profile = config.profile.resolve(&hardware);
    let recommended = resources::recommend(&hardware, &ai.catalogue).map(|m| m.id.clone());
    let local = ai.local.lock().await.status(&ai.catalogue);
    let keys = ai.catalogue.providers.iter().filter(|p| p.needs_key).filter_map(|p| keys::masked(&p.id).map(|k| (p.id.clone(), k))).collect();
    let season_cost = ai.catalogue.season_cost(&config.provider, &config.quick_model, &config.big_model);
    AiSettings {
        meter: ai.gateway.meter.lock().unwrap().clone(),
        catalogue: ai.catalogue.clone(),
        config,
        resolved_profile,
        hardware,
        recommended,
        local,
        keys,
        season_cost,
    }
}

#[tauri::command(async)]
pub async fn ai_settings(ai: State<'_, AiState>) -> Result<AiSettings, String> {
    Ok(settings(&ai).await)
}

#[tauri::command(async)]
pub async fn ai_save(ai: State<'_, AiState>, config: AiConfig) -> Result<AiSettings, String> {
    let _exclusive = ai.allocation.write().await;
    config.save(&ai.dir).map_err(|e| format!("Could not save the AI settings: {e}"))?;
    let stop_local = config != ai.config();
    *ai.config.lock().unwrap() = config;
    if stop_local {
        ai.shutdown().await;
    }
    Ok(settings(&ai).await)
}

#[tauri::command(async)]
pub async fn ai_set_key(ai: State<'_, AiState>, provider: String, key: String) -> Result<AiSettings, String> {
    keys::set(&provider, &key)?;
    Ok(settings(&ai).await)
}

#[tauri::command(async)]
pub async fn ai_clear_key(ai: State<'_, AiState>, provider: String) -> Result<AiSettings, String> {
    keys::clear(&provider)?;
    Ok(settings(&ai).await)
}

#[derive(Clone, Serialize)]
struct Progress {
    label: String,
    done: u64,
    total: Option<u64>,
}

/// Downloads the engine and a model (with progress events), then starts it.
#[tauri::command(async)]
pub async fn ai_install(app: tauri::AppHandle, ai: State<'_, AiState>, model: String, download_only: Option<bool>) -> Result<AiSettings, String> {
    let m = ai.catalogue.model(&model).ok_or("unknown model")?.clone();
    let platform = ai.hardware().platform();
    let report = move |label: &str, done: u64, total: Option<u64>| {
        let _ = app.emit("ai-progress", Progress { label: label.to_string(), done, total });
    };
    {
        // Serialize downloads on a dedicated lock rather than holding `ai.local`
        // so `ai_settings`, `ai_match_stage`, and `shutdown()` never stall.
        let _dl = ai.download_lock.lock().await;
        let files = Local::new(&ai.dir);
        files.install_server(ai.gateway.http(), &ai.catalogue, &platform, &report).await?;
        files.download_model(ai.gateway.http(), &m, &report).await?;
    }
    if download_only == Some(true) {
        return Ok(settings(&ai).await);
    }
    let _exclusive = ai.allocation.write().await;
    let cfg = {
        let mut c = ai.config.lock().unwrap();
        c.mode = Mode::Local;
        c.local_model = Some(m.id.clone());
        c.wizard_done = true;
        c.clone()
    };
    cfg.save(&ai.dir).map_err(|e| e.to_string())?;
    ensure_local(&ai, &ai.effective()).await?;
    Ok(settings(&ai).await)
}

#[tauri::command(async)]
pub async fn ai_start(ai: State<'_, AiState>) -> Result<AiSettings, String> {
    let _guard = ai.allocation.read().await;
    ensure_local(&ai, &ai.effective()).await?;
    Ok(settings(&ai).await)
}

#[tauri::command(async)]
pub async fn ai_stop(ai: State<'_, AiState>) -> Result<AiSettings, String> {
    let _exclusive = ai.allocation.write().await;
    ai.shutdown().await;
    Ok(settings(&ai).await)
}

/// Starts the local engine if the settings call for it. Returns its port.
async fn ensure_local(ai: &AiState, cfg: &AiConfig) -> Result<Option<u16>, String> {
    if cfg.mode != Mode::Local {
        return Ok(None);
    }
    let mut local = ai.local.lock().await;
    if ai.resting() {
        return Err(RESTING.into());
    }
    let m = cfg.local_model.as_deref().and_then(|id| ai.catalogue.model(id)).ok_or("Pick a model for the AI engine first.")?.clone();
    local
        .start_with_options(&m, cfg.gpu_layers, cfg.context, cfg.engine_slots(), cfg.threads, cfg.advanced.kv_quant)
        .await
        .map(Some)
}

pub(crate) async fn ask(ai: &AiState, req: &Request) -> Result<fsw_ai::Completion, String> {
    request_text(ai, req, None).await
}

async fn request_text(ai: &AiState, req: &Request, schema: Option<&serde_json::Value>) -> Result<fsw_ai::Completion, String> {
    if ai.resting() {
        return Err(RESTING.into());
    }
    let start = std::time::Instant::now();
    let _guard = ai.allocation.read().await;
    let _draw_guard = ai.drawing_rw.read().await;
    if ai.resting() {
        return Err(RESTING.into());
    }
    let result = async {
        let mut cfg = ai.effective();
        if schema.is_some() {
            // Preserve the user's stage, budget, cache and lower token caps.
            cfg.advanced.thinking = false;
            cfg.advanced.max_reply_tokens = Some(cfg.advanced.max_reply_tokens.unwrap_or(110).min(110));
            cfg.advanced.temperature = Some(cfg.advanced.temperature.unwrap_or(0.55).min(0.65));
        }
        let port = ensure_local(ai, &cfg).await?;
        let route = Gateway::route(&cfg, &ai.catalogue, req.big, port, keys::get).map_err(|e| e.to_string())?;
        if let Some(schema) = schema {
            ai.gateway.complete_structured(&cfg, &ai.catalogue, route, req, schema).await.map_err(|e| e.to_string())
        } else {
            ai.gateway.complete(&cfg, &ai.catalogue, route, req).await.map_err(|e| e.to_string())
        }
    }
    .await;
    ai.timings.lock().unwrap().observe(start.elapsed(), &result);
    result
}

/// Keeps a model's answer inside the game world: when `text_of(answer)`
/// names people or clubs the save does not know, the model is asked again
/// (up to the Developer Studio retry count) with a correction. Returns the
/// answer to use and any names still unknown, for the caller to strip.
pub(crate) async fn grounded<T>(
    state: &State<'_, AppState>,
    ai: &AiState,
    req: &Request,
    first: T,
    text_of: impl Fn(&T) -> String,
    parse: impl Fn(&str) -> Option<T>,
    earlier: &[String],
) -> (T, Vec<String>) {
    grounded_inner(state, ai, None, req, first, text_of, parse, earlier).await
}

/// Like [`grounded`], resetting and re-streaming the UI bubble on retries so
/// streamed dialogue never abruptly snaps to a different unstreamed reply.
async fn grounded_streaming<T>(
    app: &tauri::AppHandle,
    conv_id: u32,
    state: &State<'_, AppState>,
    ai: &AiState,
    req: &Request,
    first: T,
    text_of: impl Fn(&T) -> String,
    parse: impl Fn(&str) -> Option<T>,
    earlier: &[String],
) -> (T, Vec<String>) {
    grounded_inner(state, ai, Some((app, conv_id)), req, first, text_of, parse, earlier).await
}

#[allow(clippy::too_many_arguments)]
async fn grounded_inner<T>(
    state: &State<'_, AppState>,
    ai: &AiState,
    stream_target: Option<(&tauri::AppHandle, u32)>,
    req: &Request,
    first: T,
    text_of: impl Fn(&T) -> String,
    parse: impl Fn(&str) -> Option<T>,
    earlier: &[String],
) -> (T, Vec<String>) {
    use fsw_core::talk::{fresh, grounding};
    let non_user_history = req.history.iter().filter(|(is_user, _)| !*is_user).map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n");
    let name_context = format!("{}\n{}", req.system, non_user_history);
    let context = format!("{}\n{}\n{}", req.system, req.history.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n"), req.user);
    let check = |answer: &T| -> Vec<String> {
        with_career(state, |w, c, _| Ok(grounding::verify(w, c, &name_context, &text_of(answer)).err().unwrap_or_default())).unwrap_or_default()
    };
    let check_matchday = |answer: &T| -> Option<String> {
        with_career(state, |w, c, _| Ok(grounding::matchday_issue(w, c, &context, &text_of(answer)))).ok().flatten()
    };
    // Also asked again (up to its own limit) when the answer only repeats
    // what was said earlier in the chat.
    let repeats = |answer: &T| fresh::stale(&text_of(answer), earlier);
    let mut answer = first;
    let mut bad = check(&answer);
    let mut matchday_err = check_matchday(&answer);
    let mut stale = repeats(&answer);
    let (mut name_tries, mut matchday_tries, mut fresh_tries) = (0, 0, 0);
    loop {
        let fix_names = !bad.is_empty() && name_tries < grounding::RETRIES();
        let fix_matchday = matchday_err.is_some() && matchday_tries < grounding::RETRIES().max(1);
        let fix_repeat = stale && fresh_tries < fresh::RETRIES();
        if !fix_names && !fix_matchday && !fix_repeat {
            break;
        }
        let mut extra = Vec::new();
        if fix_names {
            name_tries += 1;
            extra.push(grounding::correction(&bad));
        }
        if let Some(err) = matchday_err.take().filter(|_| fix_matchday) {
            matchday_tries += 1;
            extra.push(err);
        }
        if fix_repeat {
            fresh_tries += 1;
            extra.push(fresh::correction());
        }
        let again = Request {
            system: format!("{}\n{}", req.system, extra.join("\n")),
            history: req.history.clone(),
            user: req.user.clone(),
            big: req.big,
            json_mode: req.json_mode,
        };
        let done = if let Some((app, conv_id)) = stream_target {
            // Clear the rejected streamed bubble back to the typing indicator
            // and stream the replacement response progressively.
            let _ = app.emit("talk-stream", TalkStream { id: conv_id, text: String::new() });
            ask_streaming(app, ai, conv_id, &again).await
        } else {
            ask(ai, &again).await
        };
        let Ok(c) = done else { break };
        let Some(a) = parse(&c.text) else { break };
        answer = a;
        bad = check(&answer);
        matchday_err = check_matchday(&answer);
        stale = repeats(&answer);
    }
    (answer, bad)
}

/// Starts the small model's engine if one is chosen. Returns its port.
/// Clamps slots and falls back to CPU (or skips) if running alongside the main
/// model would exceed the graphics card's VRAM budget.
async fn ensure_small(ai: &AiState, cfg: &AiConfig) -> Result<Option<u16>, String> {
    if cfg.mode != Mode::Local {
        return Ok(None);
    }
    let Some(m) = cfg.small_model.as_deref().filter(|id| Some(*id) != cfg.local_model.as_deref()).and_then(|id| ai.catalogue.model(id)).cloned() else {
        return Ok(None);
    };
    let small_ctx = cfg.context.min(4096);
    let small_slots = cfg.engine_slots().min(2);
    let kv_q = cfg.advanced.kv_quant;
    let hw = ai.hardware();
    let mut gpu_layers = cfg.gpu_layers;
    let mut threads = cfg.threads;
    if gpu_layers > 0 {
        if let Some(vram) = hw.vram_gb {
            let main_gb = cfg
                .local_model
                .as_deref()
                .and_then(|id| ai.catalogue.model(id))
                .map(|main| resources::estimate_vram_gb(main, cfg.context, cfg.engine_slots(), kv_q))
                .unwrap_or(0.0);
            let small_gb = resources::estimate_vram_gb(&m, small_ctx, small_slots, kv_q);
            if main_gb + small_gb > (vram - 0.8).max(0.0) {
                if m.cpu_ram_gb.is_some_and(|ram| hw.ram_gb >= ram) {
                    gpu_layers = 0;
                    let cores = std::thread::available_parallelism().map_or(2, usize::from) as u32;
                    let cap = cores.saturating_sub(2).clamp(1, 4);
                    threads = Some(threads.unwrap_or(cap).clamp(1, cap));
                } else {
                    return Ok(None);
                }
            }
        }
    }
    let mut small = ai.small.lock().await;
    if ai.resting() {
        return Err(RESTING.into());
    }
    // Short posts need little context and at most 2 slots.
    small.start_with_options(&m, gpu_layers, small_ctx, small_slots, threads, kv_q).await.map(Some)
}

/// A PC that cannot word background lines quickly: no graphics card with
/// room for a model (and no Apple chip sharing memory).
pub(crate) fn weak_pc(ai: &AiState) -> bool {
    let h = ai.hardware();
    !h.unified && h.vram_gb.unwrap_or(0.0) < 4.0 && h.ram_gb < 16.0
}

/// Words nobody is waiting on yet (Kickfeed posts and comments, reactions,
/// lines written ahead in idle time). They go to the small model when one is
/// chosen, leave a slot free for conversations, and give up quickly when the
/// AI is busy or the PC is weak, so the written template is used instead and
/// the game never waits.
pub(crate) async fn ask_background(ai: &AiState, req: &Request) -> Result<fsw_ai::Completion, String> {
    if ai.resting() {
        return Err(RESTING.into());
    }
    let _guard = ai.allocation.read().await;
    let _draw_guard = ai.drawing_rw.read().await;
    if ai.resting() {
        return Err(RESTING.into());
    }
    if ai.in_match() {
        return Err(fsw_ai::gateway::AiError::Busy.to_string());
    }
    let mut cfg = ai.effective();
    if cfg.templates_when_busy && cfg.mode == Mode::Local && weak_pc(ai) {
        return Err(fsw_ai::gateway::AiError::Busy.to_string());
    }
    let route = match ensure_small(ai, &cfg).await {
        Ok(Some(port)) => {
            cfg.local_model = cfg.small_model.clone();
            cfg.context = cfg.context.min(4096);
            Gateway::route(&cfg, &ai.catalogue, false, Some(port), keys::get)
        }
        Err(e) if e == RESTING => return Err(e),
        _ => {
            let port = ensure_local(ai, &cfg).await?;
            Gateway::route(&cfg, &ai.catalogue, req.big, port, keys::get)
        }
    }
    .map_err(|e| e.to_string())?;
    ai.gateway.complete_in(&cfg, &ai.catalogue, route, req, fsw_ai::gateway::Lane::Background).await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct AiTest {
    text: String,
    model: String,
    millis: u64,
    tokens_per_sec: Option<f32>,
}

#[tauri::command(async)]
pub async fn ai_test(ai: State<'_, AiState>, name: Option<String>) -> Result<AiTest, String> {
    let who = name.map(|n| n.trim().chars().take(60).collect::<String>()).filter(|n| !n.is_empty());
    let user = match &who {
        Some(n) => format!("Your new boss, {n}, has just arrived. Say hello to them in one short, warm sentence."),
        None => "Say hello to your new boss in one short, warm sentence.".into(),
    };
    let req = Request {
        system: "You are the personal assistant at a football club, keen and organised. Answer with JSON only: {\"reply\": \"...\"}".into(),
        history: vec![],
        user,
        big: false,
        json_mode: true,
    };
    let c = ask(&ai, &req).await?;
    let text = chat::parse_reply(&c.text).map(|r| r.reply).unwrap_or(c.text);
    Ok(AiTest { text, model: c.model, millis: c.millis, tokens_per_sec: c.tokens_per_sec })
}

/// Model servers running on this PC (Ollama, LM Studio).
#[tauri::command(async)]
pub async fn ai_detect(ai: State<'_, AiState>) -> Result<Vec<fsw_ai::gateway::Found>, String> {
    Ok(fsw_ai::gateway::detect_local(ai.gateway.http(), &ai.catalogue).await)
}

// ------------------------------------------------------------ conversations

#[derive(Serialize)]
pub struct TalkView {
    #[serde(flatten)]
    view: ConversationView,
    /// "classic", "local" or "online".
    voice: String,
    /// Why the last reply used the template text, if AI was meant to answer.
    ai_note: Option<String>,
    prompt_tokens: Option<u32>,
    tokens_per_sec: Option<f32>,
}

fn voice(cfg: &AiConfig) -> String {
    match cfg.mode {
        Mode::Off => "classic",
        Mode::Local => "local",
        Mode::Api => "online",
    }
    .into()
}

#[tauri::command(async)]
pub fn talk_start(state: State<AppState>, ai: State<AiState>, kind: Kind, opening: Option<Opening>) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| {
        let id = chat::start_with(w, c, kind, opening.unwrap_or_else(|| Opening::default_for(kind)))?;
        let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
        Ok(chat::view(w, c, &conv))
    })?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

fn spawn_ai_summary(app: &tauri::AppHandle, state: &State<'_, AppState>, cfg: &AiConfig, id: u32) {
    if cfg.mode == Mode::Off {
        return;
    }
    let prompt = with_career(state, |w, c, _| Ok(chat::summary_prompt(w, c, id))).ok().flatten();
    let Some((system, user)) = prompt else { return };
    let app = app.clone();
    let req = Request { system, history: vec![], user, big: false, json_mode: false };
    tauri::async_runtime::spawn(async move {
        use tauri::Manager;
        let ai = app.state::<AiState>();
        if let Ok(done) = ask_background(&ai, &req).await {
            let state = app.state::<AppState>();
            let _ = with_career(&state, |w, c, _| {
                chat::apply_ai_summary(w, c, id, &done.text);
                Ok(())
            });
            let _ = app.emit("talk-changed", id);
        }
    });
}

#[derive(Clone, Serialize)]
struct TalkStream {
    id: u32,
    text: String,
}

async fn ask_streaming(app: &tauri::AppHandle, ai: &AiState, conv_id: u32, req: &Request) -> Result<fsw_ai::Completion, String> {
    if ai.resting() {
        return Err(RESTING.into());
    }
    let start = std::time::Instant::now();
    let _guard = ai.allocation.read().await;
    let _draw_guard = ai.drawing_rw.read().await;
    if ai.resting() {
        return Err(RESTING.into());
    }
    let result = async {
        let cfg = ai.effective();
        let port = ensure_local(ai, &cfg).await?;
        let route = Gateway::route(&cfg, &ai.catalogue, req.big, port, keys::get).map_err(|e| e.to_string())?;
        let mut last_len = 0usize;
        ai.gateway
            .complete_streaming(&cfg, &ai.catalogue, route, req, |raw| {
                if let Some(reply) = fsw_ai::gateway::extract_reply_prefix(raw) {
                    if reply.len() > last_len {
                        last_len = reply.len();
                        let _ = app.emit("talk-stream", TalkStream { id: conv_id, text: reply });
                    }
                }
            })
            .await
            .map_err(|e| e.to_string())
    }
    .await;
    ai.timings.lock().unwrap().observe(start.elapsed(), &result);
    result
}

#[tauri::command(async)]
pub async fn talk_say(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    id: u32,
    text: String,
    approach: Option<Approach>,
    tone: Option<String>,
    screen_ctx: Option<fsw_core::talk::screen::ScreenContext>,
) -> Result<TalkView, String> {
    // "You take this one": whoever sits beside the manager speaks.
    let handed = with_career(&state, |_, c, _| {
        let conv = c.talk.conversations.iter().find(|x| x.id == id && x.open);
        Ok(conv.and_then(|x| fsw_core::talk::press_guest::called_on(x, &text)))
    })?;
    if let Some(asked) = handed {
        return guest_turn(app, state, ai, id, asked, Some(text)).await;
    }
    let cfg = ai.config();
    let eff = ai.effective();
    let budget = fsw_ai::gateway::prompt_budget(&eff, fsw_core::talk::prompt::MAX_TOKENS());
    let history_turns = eff.advanced.history_turns;
    let level = match cfg.intensity {
        fsw_ai::Intensity::Low => 0,
        fsw_ai::Intensity::Normal => 1,
        fsw_ai::Intensity::Rich => 2,
    };
    // With AI on, the model reads the whole chat and decides (unless AI-led
    // chats are switched off in Developer Studio).
    let led = cfg.mode != Mode::Off && chat::ai_decides();
    let plan = with_career(&state, |w, c, _| {
        ai.gateway.reset_season(c.season.year);
        chat::prepare_led_with_options(w, c, id, &text, approach, level, led, tone.as_deref(), screen_ctx.as_ref(), Some(budget), history_turns)
    })?;
    let mut note = None;
    let mut tps: Option<f32> = None;
    let reply = if cfg.mode == Mode::Off {
        None
    } else {
        let req = Request {
            system: plan.prompt.system.clone(),
            history: plan.prompt.history.clone(),
            user: plan.prompt.user.clone(),
            big: plan.prompt.big,
            json_mode: true,
        };
        match ask_streaming(&app, &ai, id, &req).await {
            Ok(c) => {
                tps = c.tokens_per_sec;
                match chat::parse_reply(&c.text) {
                    Some(r) => {
                        let text_of =
                            |r: &chat::NpcReply| format!("{} {} {}", r.reply, r.aside.clone().unwrap_or_default(), r.question.clone().unwrap_or_default());
                        // What they have already said in this chat.
                        let earlier: Vec<String> = with_career(&state, |_, c, _| {
                            Ok(c.talk
                                .conversations
                                .iter()
                                .find(|x| x.id == id)
                                .map(|x| x.turns.iter().filter(|t| !t.user).map(|t| t.text.clone()).collect())
                                .unwrap_or_default())
                        })?;
                        let (mut r, bad) = grounded_streaming(&app, id, &state, &ai, &req, r, text_of, chat::parse_reply, &earlier).await;
                        // Sentences that only repeat an earlier line go; nothing new left means the game's own words.
                        // Keep an intentionally empty `reply` when `question` carries a press follow-up.
                        let had_reply = !r.reply.trim().is_empty();
                        let has_question = r.question.as_deref().is_some_and(|q| !q.trim().is_empty());
                        if had_reply {
                            r.reply = fsw_core::talk::fresh::new_part(&r.reply, &earlier);
                            if r.reply.is_empty() && !has_question {
                                r.reply = plan.fallback.clone();
                            }
                        }
                        if !bad.is_empty() {
                            use fsw_core::talk::grounding::strip;
                            if !r.reply.is_empty() {
                                r.reply = strip(&r.reply, &bad);
                            }
                            r.aside = r.aside.map(|a| strip(&a, &bad)).filter(|a| !a.is_empty());
                            r.question = r.question.map(|q| strip(&q, &bad)).filter(|q| !q.is_empty());
                            if r.reply.is_empty() && r.question.as_deref().is_none_or(|q| q.trim().is_empty()) {
                                r.reply = plan.fallback.clone();
                            }
                        }
                        if plan.led
                            && r.changes.is_some()
                            && with_career(&state, |w, c, _| Ok(chat::verdict_readable(w, c, id, r.changes.as_ref().unwrap()))) == Ok(false)
                        {
                            note = Some("The AI's verdict could not be read, so nothing changed this turn.".to_string());
                        }
                        Some(r)
                    }
                    None => {
                        note = Some("The AI's answer could not be read, so the classic reply was used.".to_string());
                        None
                    }
                }
            }
            Err(e) => {
                note = Some(format!("Classic reply used: {e}."));
                None
            }
        }
    };
    // AI-led: the button pressed (if any) goes in as chosen; typed words are not matched to an approach.
    let chosen = if plan.led && reply.is_some() { approach } else { Some(plan.approach) };
    let mut view = with_career(&state, |w, c, _| chat::apply_led_with_context(w, c, id, &text, chosen, reply, plan.led, tone.as_deref(), screen_ctx.as_ref()))?;
    // Multi-NPC 1-hop automatic handoff (QA P1 #7): if the primary speaker directly
    // asked another live room member a question, or the manager named two members,
    // let that second NPC reply once via the LLM without requiring a manual turn.
    if plan.led && cfg.mode != Mode::Off && view.conv.open && view.conv.room.is_some() {
        let primary_reply_text = view
            .conv
            .turns
            .iter()
            .rev()
            .find(|t| !t.user && t.tone.as_deref() != Some("room") && t.tone.as_deref() != Some("aside"))
            .map(|t| t.text.clone())
            .unwrap_or_default();
        let handoff_who = with_career(&state, |w, c, _| Ok(chat::handoff_target(w, c, id, &text, &primary_reply_text))).ok().flatten();
        if let Some(target_who) = handoff_who {
            if let Ok(hp) = with_career(&state, |w, c, _| chat::prepare_handoff_with_options(w, c, id, target_who, screen_ctx.as_ref(), Some(budget), history_turns)) {
                let hreq = Request {
                    system: hp.prompt.system.clone(),
                    history: hp.prompt.history.clone(),
                    user: hp.prompt.user.clone(),
                    big: hp.prompt.big,
                    json_mode: true,
                };
                if let Ok(hc) = ask(&ai, &hreq).await {
                    if let Some(hr) = chat::parse_reply(&hc.text) {
                        let text_of = |r: &chat::NpcReply| r.reply.clone();
                        let earlier: Vec<String> = with_career(&state, |_, c, _| {
                            Ok(c.talk
                                .conversations
                                .iter()
                                .find(|x| x.id == id)
                                .map(|x| x.turns.iter().filter(|t| !t.user).map(|t| t.text.clone()).collect())
                                .unwrap_or_default())
                        })
                        .unwrap_or_default();
                        let (mut hr, bad) = grounded(&state, &ai, &hreq, hr, text_of, chat::parse_reply, &earlier).await;
                        if !bad.is_empty() && !hr.reply.is_empty() {
                            hr.reply = fsw_core::talk::grounding::strip(&hr.reply, &bad);
                        }
                        if !hr.reply.trim().is_empty() {
                            if let Ok(updated) = with_career(&state, |w, c, _| chat::apply_handoff(w, c, id, target_who, hr, screen_ctx.as_ref())) {
                                view = updated;
                            }
                        }
                    }
                }
            }
        }
    }
    if view.conv.presser.is_some() {
        reword_papers(&app, &state, &cfg, &view)?;
    } else if !view.conv.open {
        spawn_ai_summary(&app, &state, &cfg, id);
    }
    Ok(TalkView { view, voice: voice(&cfg), ai_note: note, prompt_tokens: Some(plan.prompt.tokens), tokens_per_sec: tps })
}

/// A press conference just ended: the model rewrites the next day's headlines
/// in the background (the written ones stand meanwhile), so the player is not
/// kept waiting at the end of it.
fn reword_papers(app: &tauri::AppHandle, state: &State<'_, AppState>, cfg: &AiConfig, view: &ConversationView) -> Result<(), String> {
    let id = view.conv.id;
    let printed = view.conv.presser.as_ref().is_some_and(|p| !p.headlines.is_empty());
    if cfg.mode == Mode::Off || cfg.intensity == fsw_ai::Intensity::Low || view.conv.open || !printed {
        return Ok(());
    }
    let Some(hp) = with_career(state, |w, c, _| Ok(fsw_core::talk::press::headline_prompt(w, c, &view.conv)))? else { return Ok(()) };
    let req = Request { system: hp.system, history: hp.history, user: hp.user, big: false, json_mode: true };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        use tauri::Manager;
        let ai = app.state::<AiState>();
        if let Ok(done) = ask_background(&ai, &req).await {
            let items = fsw_core::talk::press::parse_headlines_structured(&done.text);
            if !items.is_empty() {
                let state = app.state::<AppState>();
                let _ = with_career(&state, |w, c, _| {
                    fsw_core::talk::press::reword_headlines_structured(w, c, id, items);
                    Ok(())
                });
                let _ = app.emit("talk-changed", id);
            }
        }
    });
    Ok(())
}

/// Interactive, uncached completion for explicit user-triggered `AI Suggest`
/// clicks: runs on `Lane::Talk` against the main model (never starved by
/// `ask_background` or `weak_pc` limits, and never replaying a stale cached
/// batch). On the bundled local engine it also enforces `schema` so the model
/// always emits valid structured JSON.
async fn ask_suggestions(ai: &AiState, req: &Request, schema: &serde_json::Value) -> Result<fsw_ai::Completion, String> {
    if ai.resting() {
        return Err(RESTING.into());
    }
    let start = std::time::Instant::now();
    let _guard = ai.allocation.read().await;
    let _draw_guard = ai.drawing_rw.read().await;
    if ai.resting() {
        return Err(RESTING.into());
    }
    let result = async {
        let mut cfg = ai.effective();
        // Every click asks for fresh suggestions; never replay a cached batch
        // or let an unparseable response poison subsequent clicks.
        cfg.advanced.cache = false;
        let port = ensure_local(ai, &cfg).await?;
        let route = Gateway::route(&cfg, &ai.catalogue, req.big, port, keys::get).map_err(|e| e.to_string())?;
        if cfg.mode == Mode::Local && route.provider == "local" {
            cfg.advanced.thinking = false;
            cfg.advanced.max_reply_tokens = cfg.advanced.max_reply_tokens.map(|m| m.max(260));
            ai.gateway.complete_structured(&cfg, &ai.catalogue, route, req, schema).await.map_err(|e| e.to_string())
        } else {
            ai.gateway.complete(&cfg, &ai.catalogue, route, req).await.map_err(|e| e.to_string())
        }
    }
    .await;
    ai.timings.lock().unwrap().observe(start.elapsed(), &result);
    result
}

/// Generates 3 context-aware tone-tagged manager reply suggestions using the LLM
/// when enabled, falling back cleanly to rule-based suggestions when AI is off.
#[tauri::command]
pub async fn talk_suggest_replies(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    id: u32,
    avoid: Option<Vec<String>>,
) -> Result<Vec<chat::SuggestedReply>, String> {
    let mut avoid_list: Vec<String> = avoid.unwrap_or_default();
    let (system, user, fallback) = with_career(&state, |w, c, _| {
        if let Some(conv) = c.talk.conversations.iter().find(|cv| cv.id == id) {
            for line in conv.turns.iter().rev().filter(|t| t.user).take(2).map(|t| t.text.clone()) {
                if !chat::suggestion_matches_any(&line, &avoid_list) {
                    avoid_list.push(line);
                }
            }
        }
        chat::suggest_replies_prompt_avoiding(w, c, id, &avoid_list)
    })?;
    if ai.config().mode == Mode::Off {
        return Ok(fallback);
    }
    let ctx = format!("{system}\n{user}");
    let schema = chat::suggestions_schema();
    let validate = |raw: &str| -> Result<(Vec<chat::SuggestedReply>, Vec<chat::SuggestedReply>), String> {
        let parsed = chat::parse_ai_suggestions(raw).unwrap_or_default();
        if parsed.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        with_career(&state, |w, c, _| {
            let sanitized = chat::sanitize_ai_suggestions(w, c, parsed);
            let mut grounded = Vec::new();
            let mut fresh = Vec::new();
            for s in sanitized {
                let bad_name = fsw_core::talk::grounding::verify(w, c, &ctx, &s.text).is_err();
                let bad_ctx = fsw_core::talk::grounding::temporal_match_issue_plain(w, c, &ctx, &s.text).is_some();
                if bad_name || bad_ctx {
                    continue;
                }
                if !chat::suggestion_matches_any(&s.text, &avoid_list) {
                    fresh.push(s.clone());
                }
                grounded.push(s);
            }
            Ok((fresh, grounded))
        })
    };

    let req = Request { system: system.clone(), history: vec![], user: user.clone(), big: false, json_mode: true };
    let done = ask_suggestions(&ai, &req, &schema).await?;
    let (fresh, grounded) = validate(&done.text)?;
    if !fresh.is_empty() {
        return Ok(fresh);
    }

    let retry_note = if grounded.is_empty() {
        "Your previous response could not be read or failed grounding. Return ONLY valid JSON matching {\"suggestions\": [{\"tone\": \"calm\", \"text\": \"...\"}, {\"tone\": \"encouraging\", \"text\": \"...\"}, {\"tone\": \"assertive\", \"text\": \"...\"}]} using only names and facts from the context above."
    } else {
        "Your previous suggestions repeated lines already shown. Write 3 genuinely NEW, distinct manager replies with different wording and angles in the exact JSON shape {\"suggestions\": [{\"tone\": \"...\", \"text\": \"...\"}]}."
    };
    let retry_req = Request {
        system: format!("{system}\n{retry_note}"),
        history: vec![],
        user,
        big: false,
        json_mode: true,
    };
    let done2 = ask_suggestions(&ai, &retry_req, &schema).await?;
    let (fresh2, _) = validate(&done2.text)?;
    if !fresh2.is_empty() {
        return Ok(fresh2);
    }
    Err("The AI could not generate new suggestions right now — try clicking AI Suggest again.".into())
}

/// Picks who the player is talking to in a meeting (None: the whole room).
#[tauri::command(async)]
pub fn meeting_focus(state: State<AppState>, ai: State<AiState>, id: u32, who: Option<Who>) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| chat::pin(w, c, id, who))?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// Who asks next at a press conference, while the hands are up: a reporter of
/// the manager's choice, or nobody in particular for the press officer's.
#[tauri::command(async)]
pub fn press_call_on(state: State<AppState>, ai: State<AiState>, id: u32, reporter: Option<usize>) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| fsw_core::talk::press::call_on(w, c, id, reporter))?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// Who could sit beside the manager at this press conference.
#[tauri::command(async)]
pub fn press_guests(state: State<AppState>, id: u32) -> Result<fsw_core::talk::press_guest::Invitations, String> {
    with_career(&state, |w, c, _| fsw_core::talk::press_guest::invitations(w, c, id))
}

/// The manager sits down, alone (None) or with somebody from the club.
#[tauri::command(async)]
pub fn press_sit(state: State<AppState>, ai: State<AiState>, id: u32, who: Option<Who>) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| fsw_core::talk::press_guest::sit_down(w, c, id, who))?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// Whoever sits beside the manager answers, or gives a view first.
#[tauri::command(async)]
pub async fn press_guest_speak(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    id: u32,
    ask: fsw_core::talk::press_guest::Ask,
) -> Result<TalkView, String> {
    guest_turn(app, state, ai, id, ask, None).await
}

/// The rules settle how the guest answers; the model only words it.
async fn guest_turn(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    id: u32,
    asked: fsw_core::talk::press_guest::Ask,
    typed: Option<String>,
) -> Result<TalkView, String> {
    use fsw_core::talk::press_guest;
    let cfg = ai.config();
    let level = match cfg.intensity {
        fsw_ai::Intensity::Low => 0,
        fsw_ai::Intensity::Normal => 1,
        fsw_ai::Intensity::Rich => 2,
    };
    let plan = with_career(&state, |w, c, _| {
        ai.gateway.reset_season(c.season.year);
        press_guest::plan(w, c, id, asked, level)
    })?;
    let (mut note, mut tps) = (None, None);
    let mut words: Option<String> = None;
    if cfg.mode != Mode::Off {
        let p = &plan.prompt;
        let req = Request { system: p.system.clone(), history: p.history.clone(), user: p.user.clone(), big: p.big, json_mode: true };
        match ask_streaming(&app, &ai, id, &req).await {
            Ok(done) => {
                tps = done.tokens_per_sec;
                match chat::parse_reply(&done.text) {
                    Some(r) => {
                        let text_of = |r: &chat::NpcReply| r.reply.clone();
                        let earlier: Vec<String> = with_career(&state, |_, c, _| {
                            let conv = c.talk.conversations.iter().find(|x| x.id == id);
                            Ok(conv.map(|x| x.turns.iter().filter(|t| !t.user).map(|t| t.text.clone()).collect()).unwrap_or_default())
                        })?;
                        let (r, bad) = grounded_streaming(&app, id, &state, &ai, &req, r, text_of, chat::parse_reply, &earlier).await;
                        // A name that does not exist goes, and nothing left means the game's own words.
                        let fresh = fsw_core::talk::fresh::new_part(&r.reply, &earlier);
                        words = Some(if bad.is_empty() { fresh } else { fsw_core::talk::grounding::strip(&fresh, &bad) }).filter(|s| !s.trim().is_empty());
                    }
                    None => note = Some("The AI's answer could not be read, so the classic reply was used.".to_string()),
                }
            }
            Err(e) => note = Some(format!("Classic reply used: {e}.")),
        }
    }
    let view = with_career(&state, |w, c, _| press_guest::speak(w, c, id, asked, typed.as_deref(), words))?;
    reword_papers(&app, &state, &cfg, &view)?;
    Ok(TalkView { view, voice: voice(&cfg), ai_note: note, prompt_tokens: Some(plan.prompt.tokens), tokens_per_sec: tps })
}

/// Starts a two-player mediation / mentoring meeting in the manager's office.
#[tauri::command(async)]
pub fn talk_start_mediation(state: State<AppState>, ai: State<AiState>, player_a: Id, player_b: Id, reason: Option<String>) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| {
        let id = chat::start_mediation(w, c, player_a, player_b, reason.as_deref())?;
        let conv = c.talk.conversations.iter().find(|x| x.id == id).ok_or("no such conversation")?.clone();
        Ok(chat::view(w, c, &conv))
    })?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// Toggles confidentiality on an open conversation.
#[tauri::command(async)]
pub fn talk_set_confidential(state: State<AppState>, ai: State<AiState>, id: u32, confidential: bool) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| chat::set_confidential(w, c, id, confidential))?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// Pulls another club staff member or player into an active conversation on the fly.
#[tauri::command(async)]
pub fn talk_bring_in(state: State<AppState>, ai: State<AiState>, id: u32, who: Who) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| chat::bring_into_room(w, c, id, who))?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// Returns tailored 1-line Quick Word presets for a person.
#[tauri::command]
pub fn talk_quick_word_presets(state: State<AppState>, who: Who) -> Result<Vec<fsw_core::talk::quick::QuickWordPreset>, String> {
    with_career(&state, |w, c, _| Ok(fsw_core::talk::quick::quick_word_presets(w, c, who)))
}

/// Sends a lightweight 1-exchange Quick Word message (zero diary time, optional AI voicing).
#[tauri::command(async)]
pub async fn talk_quick_word(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    who: Who,
    text: String,
) -> Result<fsw_core::talk::quick::QuickWordReply, String> {
    let cfg = ai.config();
    let ai_reply = if cfg.mode == Mode::Off {
        None
    } else {
        let p = with_career(&state, |w, c, _| Ok(fsw_core::talk::quick::quick_word_prompt(w, c, who, &text)))?;
        let req = Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: false };
        let clean_line = |raw: &str| -> Option<String> {
            let stripped = fsw_core::talk::model_text::strip_thinking(raw);
            stripped
                .lines()
                .map(|l| l.trim().trim_matches('"').trim_matches('\''))
                .find(|l| !l.is_empty())
                .map(|l| l.to_string())
        };
        match ask_background(&ai, &req).await {
            Ok(done) => {
                if let Some(mut line) = clean_line(&done.text) {
                    let mut ctx = format!("{}\n{}", req.system, req.user);
                    let temporal_fix = with_career(&state, |w, c, _| {
                        Ok(fsw_core::talk::grounding::temporal_match_issue_plain(w, c, &ctx, &line))
                    })
                    .ok()
                    .flatten();
                    if let Some(correction) = temporal_fix {
                        let retry_req = Request {
                            system: format!("{}\n{}", req.system, correction),
                            history: req.history.clone(),
                            user: req.user.clone(),
                            big: false,
                            json_mode: false,
                        };
                        if let Ok(retry_done) = ask_background(&ai, &retry_req).await {
                            if let Some(retry_line) = clean_line(&retry_done.text) {
                                ctx = format!("{}\n{}", retry_req.system, retry_req.user);
                                line = retry_line;
                            }
                        }
                    }
                    let grounded = with_career(&state, |w, c, _| {
                        Ok(match fsw_core::talk::grounding::verify(w, c, &ctx, &line) {
                            Ok(()) => line.clone(),
                            Err(bad) => fsw_core::talk::grounding::strip(&line, &bad).trim().to_string(),
                        })
                    })
                    .unwrap_or(line);
                    if grounded.is_empty() { None } else { Some(grounded) }
                } else {
                    None
                }
            }
            Err(_) => None,
        }
    };
    with_career(&state, |w, c, _| fsw_core::talk::quick::apply_quick_word(w, c, who, &text, ai_reply))
}

#[derive(Deserialize)]
pub struct TunnelContext {
    pub top_player: Option<Id>,
    pub low_player: Option<Id>,
    pub subbed_player: Option<Id>,
    pub won: bool,
    pub lost: bool,
}

/// Returns brief passing encounters (post-match tunnel if `tunnel` is provided, else training ground).
#[tauri::command]
pub fn talk_micro_encounters(
    state: State<AppState>,
    tunnel: Option<TunnelContext>,
) -> Result<Vec<fsw_core::talk::quick::MicroEncounter>, String> {
    with_career(&state, |w, c, _| {
        Ok(match tunnel {
            Some(t) => fsw_core::talk::quick::tunnel_encounters(w, c, t.top_player, t.low_player, t.subbed_player, t.won, t.lost),
            None => fsw_core::talk::quick::ground_encounters(w, c),
        })
    })
}

/// Starts a brief 1–2 exchange tunnel / training-ground micro-encounter.
#[tauri::command(async)]
pub fn talk_start_micro(
    state: State<AppState>,
    ai: State<AiState>,
    encounter: fsw_core::talk::quick::MicroEncounter,
) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| {
        let id = chat::start_micro_encounter(w, c, &encounter)?;
        let conv = c.talk.conversations.iter().find(|x| x.id == id).ok_or("no such conversation")?.clone();
        Ok(chat::view(w, c, &conv))
    })?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// The user sits down at the table of `who` in the canteen.
#[tauri::command(async)]
pub fn canteen_join(state: State<AppState>, ai: State<AiState>, who: fsw_core::talk::Who) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| {
        let id = fsw_core::career::canteen::join(w, c, who)?;
        let conv = c.talk.conversations.iter().find(|x| x.id == id).ok_or("no such conversation")?.clone();
        Ok(chat::view(w, c, &conv))
    })?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

#[derive(Serialize)]
pub struct ActionDone {
    conversation: TalkView,
    negotiation: Option<u32>,
}

/// A management action from inside a conversation (time off, a promise,
/// contract talks, a scout). When AI is active and `AI_DECIDES = 1`, hard
/// mechanics run deterministically while the LLM decides the NPC's reply,
/// tone, and capped emotional/relationship verdict.
#[tauri::command(async)]
pub async fn talk_action(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    id: u32,
    action: Action,
) -> Result<ActionDone, String> {
    let cfg = ai.config();
    let eff = ai.effective();
    let budget = fsw_ai::gateway::prompt_budget(&eff, fsw_core::talk::prompt::MAX_TOKENS());
    let history_turns = eff.advanced.history_turns;
    let led = cfg.mode != Mode::Off && chat::ai_decides();

    let (prepared, plan_opt) = with_career(&state, |w, c, _| {
        ai.gateway.reset_season(c.season.year);
        let prepared = actions::perform_mechanics(w, c, id, action)?;
        let plan = if led && prepared.use_ai {
            Some(actions::prepare_ai_reaction_with_options(w, c, &prepared, Some(budget), history_turns)?)
        } else {
            None
        };
        Ok((prepared, plan))
    })?;

    let Some(plan) = plan_opt else {
        let done = with_career(&state, |w, c, _| actions::apply_fallback(w, c, &prepared))?;
        return Ok(ActionDone {
            conversation: TalkView {
                view: done.conversation,
                voice: voice(&cfg),
                ai_note: None,
                prompt_tokens: None,
                tokens_per_sec: None,
            },
            negotiation: done.negotiation,
        });
    };

    let mut note = None;
    let mut tps: Option<f32> = None;
    let req = Request {
        system: plan.prompt.system.clone(),
        history: plan.prompt.history.clone(),
        user: plan.prompt.user.clone(),
        big: plan.prompt.big,
        json_mode: true,
    };
    let reply = match ask_streaming(&app, &ai, id, &req).await {
        Ok(c) => {
            tps = c.tokens_per_sec;
            match chat::parse_reply(&c.text) {
                Some(r) => {
                    let text_of = |r: &chat::NpcReply| r.reply.clone();
                    let earlier: Vec<String> = with_career(&state, |_, c, _| {
                        Ok(c.talk
                            .conversations
                            .iter()
                            .find(|x| x.id == id)
                            .map(|x| x.turns.iter().filter(|t| !t.user).map(|t| t.text.clone()).collect())
                            .unwrap_or_default())
                    })?;
                    let (mut r, bad) = grounded_streaming(&app, id, &state, &ai, &req, r, text_of, chat::parse_reply, &earlier).await;
                    if !r.reply.trim().is_empty() {
                        r.reply = fsw_core::talk::fresh::new_part(&r.reply, &earlier);
                        if r.reply.is_empty() {
                            r.reply = plan.fallback.clone();
                        }
                    }
                    if !bad.is_empty() && !r.reply.is_empty() {
                        r.reply = fsw_core::talk::grounding::strip(&r.reply, &bad);
                    }
                    if r.reply.trim().is_empty() {
                        r.reply = plan.fallback.clone();
                    }
                    Some(r)
                }
                None => {
                    note = Some("The AI's answer could not be read, so the classic reply was used.".to_string());
                    None
                }
            }
        }
        Err(e) => {
            note = Some(format!("Classic reply used: {e}."));
            None
        }
    };

    let done = with_career(&state, |w, c, _| actions::apply_ai_reaction(w, c, &prepared, reply))?;
    Ok(ActionDone {
        conversation: TalkView {
            view: done.conversation,
            voice: voice(&cfg),
            ai_note: note,
            prompt_tokens: Some(plan.prompt.tokens),
            tokens_per_sec: tps,
        },
        negotiation: done.negotiation,
    })
}

#[derive(Serialize)]
pub struct ApplyTacticDone {
    message: String,
    view: Option<TalkView>,
}

/// Applies a staff-suggested tactical tweak from a chat card (Option 1B).
#[tauri::command(async)]
pub fn talk_apply_tactic(
    state: State<AppState>,
    ai: State<AiState>,
    conv_id: Option<u32>,
    tactic: fsw_core::talk::verdict::SuggestedTactic,
) -> Result<ApplyTacticDone, String> {
    let (message, conv_view) = with_career(&state, |w, c, _| {
        let msg = chat::apply_suggested_tactic(w, c, conv_id, &tactic)?;
        let cv = conv_id
            .and_then(|id| c.talk.conversations.iter().find(|x| x.id == id).cloned())
            .map(|conv| chat::view(w, c, &conv));
        Ok((msg, cv))
    })?;
    let cfg = ai.config();
    Ok(ApplyTacticDone {
        message,
        view: conv_view.map(|v| TalkView { view: v, voice: voice(&cfg), ai_note: None, prompt_tokens: None, tokens_per_sec: None }),
    })
}

#[tauri::command(async)]
pub fn talk_finish(app: tauri::AppHandle, state: State<AppState>, ai: State<AiState>, id: u32) -> Result<TalkView, String> {
    let (was_open, view) = with_career(&state, |w, c, _| {
        let open = c.talk.conversations.iter().any(|x| x.id == id && x.open);
        let v = chat::finish(w, c, id)?;
        Ok((open, v))
    })?;
    let cfg = ai.config();
    if was_open {
        spawn_ai_summary(&app, &state, &cfg, id);
    }
    Ok(TalkView { view, voice: voice(&cfg), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// The player walks away from a talk face to face or a meeting before the
/// end: it ends without the rest of its time, and they are put out.
#[tauri::command(async)]
pub fn talk_walk_out(app: tauri::AppHandle, state: State<AppState>, ai: State<AiState>, id: u32) -> Result<TalkView, String> {
    let (was_open, view) = with_career(&state, |w, c, _| {
        let open = c.talk.conversations.iter().any(|x| x.id == id && x.open);
        let v = chat::walk_out(w, c, id)?;
        Ok((open, v))
    })?;
    let cfg = ai.config();
    if was_open {
        spawn_ai_summary(&app, &state, &cfg, id);
    }
    Ok(TalkView { view, voice: voice(&cfg), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// Raises an agenda item in a meeting under way.
#[tauri::command(async)]
pub fn meeting_raise(state: State<AppState>, ai: State<AiState>, id: u32, topic: fsw_core::career::agenda::Topic) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| {
        fsw_core::career::agenda::raise(w, c, id, topic)?;
        let conv = c.talk.conversations.iter().find(|x| x.id == id).ok_or("no such conversation")?.clone();
        Ok(chat::view(w, c, &conv))
    })?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

#[derive(Serialize)]
pub struct TalkSummary {
    id: u32,
    kind: Kind,
    with_name: String,
    date: fsw_core::date::Date,
    open: bool,
    summary: Option<String>,
    method: fsw_core::talk::comms::Method,
    place: fsw_core::talk::comms::Place,
}

pub(crate) fn talk_summaries(c: &fsw_core::career::Career) -> Vec<TalkSummary> {
    c.talk
        .conversations
        .iter()
        .rev()
        .map(|x| TalkSummary {
            id: x.id,
            kind: x.kind,
            with_name: x.with_name.clone(),
            date: x.date,
            open: x.open,
            summary: x.summary.clone(),
            method: x.method,
            place: x.place,
        })
        .collect()
}

#[tauri::command(async)]
pub fn talk_list(state: State<AppState>) -> Result<Vec<TalkSummary>, String> {
    with_career_read(&state, "talk_list", |_, c, _| Ok(talk_summaries(c)))
}

#[tauri::command(async)]
pub fn talk_get(state: State<AppState>, ai: State<AiState>, id: u32) -> Result<TalkView, String> {
    let view = with_career(&state, |w, c, _| {
        let conv = c.talk.conversations.iter().find(|x| x.id == id).ok_or("no such conversation")?.clone();
        Ok(chat::view(w, c, &conv))
    })?;
    Ok(TalkView { view, voice: voice(&ai.config()), ai_note: None, prompt_tokens: None, tokens_per_sec: None })
}

/// Enrolls a player or staff member in a language class (club-funded or self-initiated).
#[tauri::command(async)]
pub fn language_course_start(state: State<AppState>, who: Who, language: Option<String>, club_paid: bool) -> Result<String, String> {
    with_career(&state, |w, c, _| talk::start_language_course(w, c, who, language.as_deref(), club_paid))
}

// --------------------------------------------------------- knowledge view

#[derive(Serialize)]
pub struct Person {
    who: Who,
    name: String,
    role: String,
}

/// People for the knowledge inspector: your club first, then everyone else
/// whose name matches.
#[tauri::command(async)]
pub fn knowledge_people(state: State<AppState>, query: String) -> Result<Vec<Person>, String> {
    with_career(&state, |w, c, _| {
        let q = query.to_lowercase();
        let mut out = vec![Person { who: Who::User, name: "You".into(), role: talk::user_title(w, c) }];
        let mut add = |who: Who| {
            let name = talk::name(w, c, who);
            if q.is_empty() || name.to_lowercase().contains(&q) {
                out.push(Person { who, name, role: talk::role_text(w, c, who) });
            }
        };
        let club = c.club_id;
        if let Some(o) = w.club(club).map(|x| x.owner_id) {
            add(Who::Owner(o));
        }
        for s in w.club_staff(club) {
            add(Who::Staff(s.id));
        }
        for p in w.squad(club) {
            add(Who::Player(p.id));
        }
        if !q.is_empty() {
            for a in &w.agents {
                add(Who::Agent(a.id));
            }
            for j in &w.journalists {
                add(Who::Journalist(j.id));
            }
            for p in w.players.iter().filter(|p| p.club_id != Some(club)) {
                add(Who::Player(p.id));
            }
        }
        out.truncate(80);
        Ok(out)
    })
}

#[derive(Serialize)]
pub struct Knowledge {
    who: Who,
    name: String,
    role: String,
    quadrants: Quadrants,
    /// How they feel about you, and you about them.
    towards_you: Rel,
    from_you: Rel,
    mood: Option<i8>,
    facts_total: usize,
}

#[tauri::command(async)]
pub fn knowledge(state: State<AppState>, who: Who) -> Result<Knowledge, String> {
    with_career(&state, |w, c, _| {
        let mood = match who {
            Who::Player(id) if w.player(id).is_some_and(|p| p.club_id == Some(c.club_id)) => Some(c.talk.mood(id)),
            _ => None,
        };
        Ok(Knowledge {
            who,
            name: talk::name(w, c, who),
            role: talk::role_text(w, c, who),
            quadrants: facts::quadrants(w, c, &c.talk, who),
            towards_you: relations::get(w, c, who, Who::User),
            from_you: relations::get(w, c, Who::User, who),
            mood,
            facts_total: c.talk.facts.len(),
        })
    })
}

/// Player ids with their mood, for the squad screen.
#[tauri::command(async)]
pub fn squad_moods(state: State<AppState>) -> Result<Vec<(Id, i8)>, String> {
    with_career(&state, |w, c, _| Ok(w.squad(c.club_id).map(|p| (p.id, c.talk.mood(p.id))).collect()))
}

#[derive(Serialize)]
pub struct TeamTalkReply {
    /// The tone the manager's words were read as.
    tone: fsw_core::matchsim::engine::Shout,
    /// How the talk landed, from the rules; empty when it changed nothing.
    line: String,
    /// What the players said back.
    said: Vec<fsw_core::career::teamtalk::Said>,
    snapshot: fsw_core::matchsim::engine::LiveSnapshot,
    voice: String,
    ai_note: Option<String>,
    /// Patience the audience has left (0 to 100), for a dressing-room talk.
    patience: Option<i32>,
    listening: fsw_core::career::teamtalk::Listening,
    /// Players singled out by name, and how it landed with each.
    singled: Vec<(Id, String)>,
    /// What talking on did once they had stopped listening.
    effect: Option<String>,
    /// How each man of the matchday squad feels now, -1 to 1.
    feelings: Vec<(Id, f32)>,
}

/// How each man of the matchday squad feels, -1 to 1, for the 3D dressing
/// room. A talk returns the same list, so the difference is his reaction.
#[tauri::command(async)]
pub fn talk_feelings(state: State<AppState>) -> Result<Vec<(Id, f32)>, String> {
    let live = state.live.lock().map_err(|e| e.to_string())?;
    Ok(live.as_ref().ok_or("no match is being played")?.feelings())
}

/// The tone that the rules hear in the manager's words, at once. The players
/// in the 3D dressing room look up at it while the AI still thinks.
#[tauri::command(async)]
pub fn talk_tone(text: String) -> fsw_core::matchsim::engine::Shout {
    fsw_core::career::teamtalk::read_tone(&talk::mentions::plain(&text))
}

/// The manager talks to the team or one player: in the dressing room or
/// from the touchline. With AI on (and AI-led match day on in Developer
/// Studio) the model judges how it lands and the game applies its capped
/// verdict; a quick shout button stays instant, on rules. With AI off, or
/// when the model does not answer, the rules read the tone and decide.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn match_talk(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    phase: fsw_core::career::teamtalk::Phase,
    player: Option<Id>,
    text: String,
    shout: Option<fsw_core::matchsim::engine::Shout>,
    apply: bool,
    history: Vec<(bool, String)>,
    at_frame: Option<u32>,
) -> Result<TeamTalkReply, String> {
    use fsw_core::career::match_ai;
    use fsw_core::career::teamtalk::{self as tt, Listening, Phase};
    use fsw_core::matchsim::engine::MatchCommand;
    let text: String = text.trim().chars().take(900).collect();
    let plain = talk::mentions::plain(&text);
    if plain.trim().is_empty() {
        return Err("say something first".into());
    }
    // In the stands (sent off or banned) the manager has no voice on the
    // touchline, and none in the dressing room unless the Studio allows it.
    if phase != Phase::FullTime {
        let live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_ref().ok_or("no match is being played")?;
        if let Some(why) = fsw_core::career::confront::voice_blocked(session, phase != Phase::InPlay) {
            return Err(why);
        }
    }
    let cfg = ai.config();
    let eff = ai.effective();
    let budget = fsw_ai::gateway::prompt_budget(&eff, 4096);
    let history_turns = eff.advanced.history_turns;
    // A quick shout button during play is instant and on rules.
    let led = cfg.mode != Mode::Off && match_ai::ai_decides() && !(phase == Phase::InPlay && shout.is_some());
    let rules_tone = shout.unwrap_or_else(|| tt::read_tone(&plain));
    // Patience: every line costs some; once it runs out they stop listening.
    let (patience, listening, mentioned) = {
        let mut live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_mut().ok_or("no match is being played")?;
        if phase == Phase::InPlay {
            (None, Listening::Attentive, Vec::new())
        } else {
            let (cost, named) = with_career(&state, |w, c, _| {
                let cost = tt::patience_cost(w, c, session, phase, player, &plain, apply, rules_tone);
                let named = if player.is_none() { tt::mentioned(w, c, session, &text) } else { Vec::new() };
                Ok((cost, named))
            })?;
            let (before, after) = session.listen(&tt::patience_key(phase, player), tt::patience_start(phase), cost);
            let listening = if before <= 0 { Listening::TunedOut } else { tt::listening(after.max(1)) };
            (Some(after), listening, named)
        }
    };
    let extra = tt::Extra { mentioned: mentioned.clone(), listening };
    let mut note = None;
    // AI-led: the model reads it and decides; the game caps and applies.
    if led && listening != Listening::TunedOut {
        let (req, names, roster, opps) = {
            let live = state.live.lock().map_err(|e| e.to_string())?;
            let session = live.as_ref().ok_or("no match is being played")?;
            with_career(&state, |w, c, _| {
                let (p, roster) = match_ai::talk_prompt_at_with_options(
                    w,
                    c,
                    session,
                    phase,
                    player,
                    shout,
                    &plain,
                    &history,
                    &extra,
                    Some(budget),
                    history_turns,
                    at_frame,
                );
                let opps = match_ai::opp_roster(w, c, session);
                Ok((
                    Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: true },
                    tt::speaker_names(w, c, session, player),
                    roster,
                    opps,
                ))
            })?
        };
        let one = player;
        let parse = |t: &str| match_ai::parse_talk_with_opps(t, &names, &roster, &opps, one);
        match ask(&ai, &req).await {
            Ok(c) => match parse(&c.text) {
                Some(first) => {
                    let text_of = |r: &(Vec<tt::Said>, Option<match_ai::TalkVerdict>)| r.0.iter().map(|s| s.text.clone()).collect::<Vec<_>>().join(" ");
                    let ((mut said, mut verdict), bad) = grounded(&state, &ai, &req, first, text_of, parse, &tt::earlier_lines(&history)).await;
                    if !bad.is_empty() {
                        use fsw_core::talk::grounding::strip;
                        for s in &mut said {
                            s.text = strip(&s.text, &bad);
                        }
                        said.retain(|s| !s.text.is_empty());
                    }
                    // Lines already said in this talk are dropped; when every
                    // line is a copy, the model is asked once more.
                    let earlier = tt::earlier_lines(&history);
                    let had = !said.is_empty();
                    said.retain(|s| !tt::is_repeat(&s.text, &earlier));
                    if had && said.is_empty() {
                        let again = Request {
                            system: format!(
                                "{}\nYour last answer copied replies already said in this talk. Write completely new reactions to the manager's new words.",
                                req.system
                            ),
                            history: req.history.clone(),
                            user: req.user.clone(),
                            big: req.big,
                            json_mode: req.json_mode,
                        };
                        if let Ok(c) = ask(&ai, &again).await {
                            if let Some((s2, v2)) = parse(&c.text) {
                                let context = format!("{}\n{}", req.system, req.user);
                                let known =
                                    |t: &str| with_career(&state, |w, c, _| Ok(fsw_core::talk::grounding::verify(w, c, &context, t).is_ok())).unwrap_or(false);
                                said = s2.into_iter().filter(|s| !tt::is_repeat(&s.text, &earlier) && known(&s.text)).collect();
                                if v2.is_some() {
                                    verdict = v2;
                                }
                            }
                        }
                    }
                    // Fallback: if the manager typed a clear tactical/dark-arts order and the LLM forgot "orders", catch it!
                    if phase != Phase::FullTime {
                        if let Some(v) = verdict.as_mut() {
                            if v.orders.is_empty() {
                                v.orders = match_ai::parse_natural_orders(&roster, &opps, one, &plain);
                            }
                        }
                    }
                    let mut live = state.live.lock().map_err(|e| e.to_string())?;
                    let session = live.as_mut().ok_or("no match is being played")?;
                    let (tone, line, singled) = match &verdict {
                        Some(v) => {
                            let landed = with_career(&state, |w, c, _| match_ai::apply_talk(w, c, session, phase, player, v))?;
                            if apply && phase == Phase::InPlay {
                                if let Some(id) = player {
                                    with_career(&state, |w, c, _| Ok(note_private(w, c, session, Listener::Player(id), &plain)))?;
                                }
                            }
                            (v.tone.unwrap_or(rules_tone), landed.line, landed.singled)
                        }
                        None => {
                            note = Some("The AI's verdict could not be read, so nothing changed this time.".to_string());
                            (rules_tone, String::new(), Vec::new())
                        }
                    };
                    let used_ai = !said.is_empty();
                    if said.is_empty() {
                        // The game's own lines, when the model only repeated itself.
                        said = with_career(&state, |w, c, _| Ok(tt::classic_reply(w, c, session, phase, player, tone, true, &plain, &extra)))?;
                        said.retain(|s| !tt::is_repeat(&s.text, &earlier));
                    }
                    if said.is_empty() {
                        said.push(tt::Said { speaker: None, text: "The players listen and nod.".into() });
                    }
                    let used_voice = if used_ai { voice(&cfg) } else { "classic".to_string() };
                    return Ok(TeamTalkReply {
                        tone,
                        line,
                        said,
                        snapshot: session.snapshot(),
                        voice: used_voice,
                        ai_note: note,
                        patience,
                        listening,
                        singled,
                        effect: None,
                        feelings: session.feelings(),
                    });
                }
                None => note = Some("The AI's answer could not be read, so the classic rules decided.".to_string()),
            },
            Err(e) => note = Some(format!("Classic rules used: {e}.")),
        }
    }
    let tone = rules_tone;
    let (line, snapshot, feelings, req, names, classic, singled, effect) = {
        let mut live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_mut().ok_or("no match is being played")?;
        let mut effect = None;
        let mut line = if listening == Listening::TunedOut {
            effect = Some(match phase {
                Phase::FullTime => {
                    session.post_mood(player, -2)?;
                    "They have stopped listening; going on only annoys them.".to_string()
                }
                _ => session.command(MatchCommand::Grate { player })?.0,
            });
            String::new()
        } else if apply {
            match phase {
                Phase::FullTime if session.post_talk_given(player) => String::new(),
                Phase::FullTime => session.post_talk(tone, player)?,
                Phase::InPlay => {
                    let cmd = match player {
                        Some(p) => MatchCommand::Talk { player: p, shout: tone },
                        None => MatchCommand::Shout { shout: tone, team_talk: false },
                    };
                    session.command(cmd)?.0
                }
                _ => {
                    let cmd = match player {
                        Some(p) => MatchCommand::Talk { player: p, shout: tone },
                        None => MatchCommand::Shout { shout: tone, team_talk: true },
                    };
                    session.command(cmd)?.0
                }
            }
        } else {
            String::new()
        };
        // Swearing at them costs more than the tone it reads as.
        if apply && listening != Listening::TunedOut {
            if let Some(x) = tt::abuse_fallout(session, phase, player, &plain) {
                line = if line.is_empty() { x } else { format!("{line} {x}") };
            }
        }
        // Players named with @ get the message personally, once per break.
        let mut singled = Vec::new();
        if listening != Listening::TunedOut {
            for &id in &mentioned {
                if !session.single_out(phase, id) {
                    continue;
                }
                let on_pitch = session.snapshot().players.iter().any(|p| p.id == id && p.on_pitch && usize::from(p.team) == session.side());
                let r = match phase {
                    Phase::FullTime if session.post_talk_given(Some(id)) => continue,
                    Phase::FullTime => session.post_talk(tone, Some(id)),
                    _ if on_pitch => session.command(MatchCommand::Talk { player: id, shout: tone }).map(|x| x.0),
                    _ => {
                        let lift = with_career(&state, |w, c, _| Ok(tt::brief_lift(w, c, session, id, tone)))?;
                        session.command(MatchCommand::Brief { player: id, shout: tone, lift }).map(|x| x.0)
                    }
                };
                if let Ok(l) = r {
                    singled.push((id, l));
                }
            }
            // Classic / AI-off typed shouts ALSO execute clear tactical & dark-arts orders!
            if phase != Phase::FullTime && shout.is_none() {
                let (own_roster, opp_list) = with_career(&state, |w, c, _| {
                    let own: Vec<(Id, String)> = session
                        .snapshot()
                        .players
                        .iter()
                        .filter(|p| usize::from(p.team) == session.side() && p.on_pitch)
                        .map(|p| (p.id, talk::name(w, c, talk::Who::Player(p.id))))
                        .collect();
                    Ok((own, match_ai::opp_roster(w, c, session)))
                })?;
                let parsed = match_ai::parse_natural_orders(&own_roster, &opp_list, player, &plain);
                for (pid, order) in parsed {
                    if let Ok((reply, _)) = session.command(MatchCommand::Order { player: pid, order }) {
                        if !line.is_empty() {
                            line.push(' ');
                        }
                        line.push_str(&reply);
                        singled.push((pid, reply));
                    }
                }
            }
        }
        let landed = if line.is_empty() { "They listen; nothing has changed since the talk.".to_string() } else { line.clone() };
        let (req, names, classic) = with_career(&state, |w, c, _| {
            if apply && phase == Phase::InPlay {
                if let Some(id) = player {
                    note_private(w, c, session, Listener::Player(id), &plain);
                }
            }
            let p = tt::build_prompt_at_with_options(w, c, session, phase, player, tone, &plain, &landed, &history, &extra, Some(budget), history_turns, at_frame);
            let classic = tt::classic_reply(w, c, session, phase, player, tone, !line.is_empty() || !apply, &plain, &extra);
            Ok((Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: false }, tt::speaker_names(w, c, session, player), classic))
        })?;
        (line, session.snapshot(), session.feelings(), req, names, classic, singled, effect)
    };
    let mut said = Vec::new();
    // The model was already asked (and failed) in AI-led mode; with AI on but
    // led off, it words the rules' outcome.
    if cfg.mode != Mode::Off && !led {
        match ask(&ai, &req).await {
            Ok(c) => said = tt::parse_reply(&c.text, &names),
            Err(e) => note = Some(format!("Classic reply used: {e}.")),
        }
    } else if led && listening == Listening::TunedOut {
        if let Ok(c) = ask(&ai, &req).await {
            said = tt::parse_reply(&c.text, &names);
        }
    }
    let earlier = tt::earlier_lines(&history);
    said.retain(|s| !tt::is_repeat(&s.text, &earlier));
    let used_ai = !said.is_empty();
    if said.is_empty() {
        said = classic;
    }
    if said.is_empty() {
        let fallback = if line.is_empty() { "The players listen and nod.".to_string() } else { line.clone() };
        said.push(tt::Said { speaker: None, text: fallback });
    }
    let used_voice = if used_ai { voice(&cfg) } else { "classic".to_string() };
    Ok(TeamTalkReply { tone, line, said, snapshot, voice: used_voice, ai_note: note, patience, listening, singled, effect, feelings })
}

/// Who the manager could ask to speak to the team in a team talk.
#[tauri::command(async)]
pub fn talk_guests(state: State<AppState>) -> Result<Vec<fsw_core::career::teamtalk::GuestOption>, String> {
    let live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_ref().ok_or("no match is being played")?;
    with_career(&state, |w, c, _| Ok(fsw_core::career::teamtalk::guest_options(w, c, session)))
}

#[derive(Serialize)]
pub struct GuestReply {
    tone: fsw_core::matchsim::engine::Shout,
    /// How much his words carried, 0 to 1.
    power: f32,
    line: String,
    said: Vec<fsw_core::career::teamtalk::Said>,
    snapshot: fsw_core::matchsim::engine::LiveSnapshot,
    voice: String,
    ai_note: Option<String>,
    /// How each man of the matchday squad feels now, -1 to 1.
    feelings: Vec<(Id, f32)>,
}

/// Asks the captain, a senior player or a coach to speak to the team. Once
/// per break. How much his words can carry depends on who he is; with AI on
/// the model writes the speech and judges how it lands with each player
/// (capped, and scaled by his weight in the room).
#[tauri::command(async)]
pub async fn match_talk_guest(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    phase: fsw_core::career::teamtalk::Phase,
    who: Who,
) -> Result<GuestReply, String> {
    use fsw_core::career::match_ai;
    use fsw_core::career::teamtalk::{self as tt, Phase};
    use fsw_core::matchsim::engine::MatchCommand;
    let cfg = ai.config();
    let led = cfg.mode != Mode::Off && match_ai::ai_decides();
    let (g, led_req) = {
        let live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_ref().ok_or("no match is being played")?;
        if session.guest_spoke(phase) {
            return Err("someone has already spoken to the team at this break".into());
        }
        with_career(&state, |w, c, _| {
            let g = tt::guest(w, c, session, phase, who)?;
            let led_req = led.then(|| {
                let (p, roster) = match_ai::guest_prompt(w, c, session, phase, &g);
                (Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: true }, tt::guest_names(w, c, session, &g), roster)
            });
            Ok((g, led_req))
        })?
    };
    let mut note = None;
    if let Some((req, names, roster)) = led_req {
        let parse = |t: &str| match_ai::parse_talk(t, &names, &roster, None);
        match ask(&ai, &req).await {
            Ok(c) => match parse(&c.text) {
                // The speech must come from him.
                Some(first) if first.0.first().and_then(|s| s.speaker.as_deref()) == Some(g.name.as_str()) => {
                    let text_of = |r: &(Vec<tt::Said>, Option<match_ai::TalkVerdict>)| r.0.iter().map(|s| s.text.clone()).collect::<Vec<_>>().join(" ");
                    let ((mut said, verdict), bad) = grounded(&state, &ai, &req, first, text_of, parse, &[]).await;
                    if !bad.is_empty() {
                        use fsw_core::talk::grounding::strip;
                        for s in &mut said {
                            s.text = strip(&s.text, &bad);
                        }
                        said.retain(|s| !s.text.is_empty());
                    }
                    let mut live = state.live.lock().map_err(|e| e.to_string())?;
                    let session = live.as_mut().ok_or("no match is being played")?;
                    if session.guest_spoke(phase) {
                        return Err("someone has already spoken to the team at this break".into());
                    }
                    let (tone, line) = match &verdict {
                        Some(v) => {
                            let l = with_career(&state, |w, c, _| match_ai::apply_guest(w, c, session, phase, &g, v))?;
                            (v.tone.unwrap_or(g.tone), l.line)
                        }
                        None => {
                            note = Some("The AI's verdict could not be read, so the speech changed nothing.".to_string());
                            (g.tone, String::new())
                        }
                    };
                    session.mark_guest(phase);
                    let used_ai = !said.is_empty();
                    if said.is_empty() {
                        said = with_career(&state, |w, c, _| Ok(tt::guest_reply(w, c, session, phase, &g)))?;
                    }
                    let used_voice = if used_ai { voice(&cfg) } else { "classic".to_string() };
                    return Ok(GuestReply { tone, power: g.power, line, said, snapshot: session.snapshot(), voice: used_voice, ai_note: note, feelings: session.feelings() });
                }
                _ => note = Some("The AI's answer could not be read, so the classic rules decided.".to_string()),
            },
            Err(e) => note = Some(format!("Classic rules used: {e}.")),
        }
    }
    let (line, snapshot, feelings, req, names, classic) = {
        let mut live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_mut().ok_or("no match is being played")?;
        if session.guest_spoke(phase) {
            return Err("someone has already spoken to the team at this break".into());
        }
        let line = match phase {
            Phase::FullTime => {
                let snap = session.snapshot();
                let side = session.side();
                let diff = i32::from(snap.score[side]) - i32::from(snap.score[1 - side]);
                let (delta, _) = tt::after_match(g.tone, diff, 6.8, false);
                session.post_mood(None, (delta as f32 * g.power).round() as i32)?;
                g.line.clone()
            }
            _ => {
                let effect = session.command(MatchCommand::Rally { shout: g.tone, power: g.power })?.0;
                format!("{} {effect}", g.line)
            }
        };
        session.mark_guest(phase);
        let (req, names, classic) = with_career(&state, |w, c, _| {
            let p = tt::guest_prompt(w, c, session, phase, &g);
            Ok((
                Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: false },
                tt::guest_names(w, c, session, &g),
                tt::guest_reply(w, c, session, phase, &g),
            ))
        })?;
        (line, session.snapshot(), session.feelings(), req, names, classic)
    };
    let mut said = Vec::new();
    if cfg.mode != Mode::Off && !led {
        match ask(&ai, &req).await {
            Ok(c) => said = tt::parse_reply(&c.text, &names),
            Err(e) => note = Some(format!("Classic reply used: {e}.")),
        }
    }
    // The speech must come from him; otherwise use the classic words.
    let used_ai = said.first().and_then(|s| s.speaker.as_deref()) == Some(g.name.as_str());
    if !used_ai {
        said = classic;
    }
    let used_voice = if used_ai { voice(&cfg) } else { "classic".to_string() };
    Ok(GuestReply { tone: g.tone, power: g.power, line, said, snapshot, voice: used_voice, ai_note: note, feelings })
}

/// Everyone on the bench: staff and the substitutes still free.
#[tauri::command(async)]
pub fn bench_view(state: State<AppState>) -> Result<Vec<fsw_core::career::bench::BenchPerson>, String> {
    let live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_ref().ok_or("no match is being played")?;
    with_career(&state, |w, c, _| Ok(fsw_core::career::bench::bench(w, c, session)))
}

#[derive(Serialize)]
pub struct BenchReply {
    said: fsw_core::career::teamtalk::Said,
    /// What happened (warming up, a word that landed), if anything.
    line: String,
    ask: fsw_core::career::bench::Ask,
    bench: Vec<fsw_core::career::bench::BenchPerson>,
    snapshot: fsw_core::matchsim::engine::LiveSnapshot,
    voice: String,
    ai_note: Option<String>,
}

/// A word with someone on the bench during the match: advice from the
/// staff, or warm up / are you ready / a word before going on for a sub.
/// With AI on, the model works out what was asked (staff answer from what
/// they can see of the match and never invent numbers; a substitute's
/// reaction and lift are the model's, capped). The bench buttons (`ask_as`)
/// stay instant, on rules.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn bench_talk(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    who: Who,
    text: String,
    shout: Option<fsw_core::matchsim::engine::Shout>,
    ask_as: Option<fsw_core::career::bench::Ask>,
    history: Vec<(bool, String)>,
    at_frame: Option<u32>,
) -> Result<BenchReply, String> {
    use fsw_core::career::bench::{self, Ask};
    use fsw_core::career::match_ai;
    use fsw_core::career::teamtalk as tt;
    use fsw_core::matchsim::engine::MatchCommand;
    let text: String = text.trim().chars().take(400).collect();
    let plain = talk::mentions::plain(&text);
    if plain.trim().is_empty() {
        return Err("say something first".into());
    }
    // From the stands the manager can phone his staff, not talk to the subs.
    if matches!(who, Who::Player(_)) {
        let live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_ref().ok_or("no match is being played")?;
        if let Some(why) = fsw_core::career::confront::voice_blocked(session, false) {
            return Err(why);
        }
    }
    let cfg = ai.config();
    let eff = ai.effective();
    let budget = fsw_ai::gateway::prompt_budget(&eff, 4096);
    let history_turns = eff.advanced.history_turns;
    let led = cfg.mode != Mode::Off && match_ai::ai_decides() && ask_as.is_none();
    let mut note = None;
    // AI-led: the model reads the request first.
    if led {
        let (req, name, known) = {
            let live = state.live.lock().map_err(|e| e.to_string())?;
            let session = live.as_ref().ok_or("no match is being played")?;
            with_career(&state, |w, c, _| {
                let name = talk::name(w, c, who);
                let (facts, asked, rule, json_mode) = match who {
                    Who::Staff(id) => {
                        if !w.staff.iter().any(|s| s.id == id && s.club_id == Some(c.club_id)) {
                            return Err("he is not on your staff".into());
                        }
                        let mut facts = match_ai::staff_facts_at(w, c, session, id, at_frame);
                        let extra = fsw_core::career::analyst::referral(w, c, id, &plain);
                        let rule = if extra.is_empty() {
                            match_ai::STAFF_RULE.to_string()
                        } else {
                            format!(
                                "{} The manager wants numbers you do not keep: say so, and say what your observations say about who has them.",
                                match_ai::STAFF_RULE
                            )
                        };
                        facts.extend(extra);
                        (facts, Ask::Advice, rule, false)
                    }
                    Who::Player(id) => {
                        if !session.sheets()[session.side()].bench.iter().any(|p| p.id == id) {
                            return Err("he is not on the bench".into());
                        }
                        (bench::sub_state(w, c, session, id), Ask::Chat, match_ai::sub_rule(), true)
                    }
                    _ => return Err("only staff and substitutes sit on the bench".into()),
                };
                let mut p = bench::bench_prompt_at_with_options(w, c, session, who, asked, &facts, "", &plain, &history, Some(budget), history_turns, at_frame);
                p.system.push_str(&rule);
                let snap = session.snapshot_at(at_frame);
                let known = format!("{} {} {} {}", facts.join(" "), snap.minute, snap.score[0], snap.score[1]);
                Ok((Request { system: p.system, history: p.history, user: p.user, big: false, json_mode }, name, known))
            })?
        };
        match (who, ask(&ai, &req).await) {
            (Who::Staff(_), Ok(c)) => {
                if let Some(said) = bench::parse_bench(&c.text, &name) {
                    let earlier = fsw_core::talk::fresh::theirs(&history);
                    let (mut said, bad) = grounded(&state, &ai, &req, said, |s: &tt::Said| s.text.clone(), |t| bench::parse_bench(t, &name), &earlier).await;
                    if !bad.is_empty() {
                        said.text = fsw_core::talk::grounding::strip(&said.text, &bad);
                    }
                    said.text = match_ai::only_real_numbers(&said.text, &known);
                    said.text = fsw_core::talk::fresh::new_part(&said.text, &earlier);
                    if let Who::Staff(sid) = who {
                        let _ = with_career(&state, |w, c, _| Ok(fsw_core::career::analyst::ask_for_one(w, c, sid, &plain)));
                    }
                    if !said.text.is_empty() {
                        let mut live = state.live.lock().map_err(|e| e.to_string())?;
                        let session = live.as_mut().ok_or("no match is being played")?;
                        if let Who::Staff(id) = who {
                            with_career(&state, |w, c, _| Ok(note_private(w, c, session, Listener::Staff(id), &plain)))?;
                        }
                        let bench_now = with_career(&state, |w, c, _| Ok(bench::bench(w, c, session)))?;
                        return Ok(BenchReply { said, line: String::new(), ask: Ask::Advice, bench: bench_now, snapshot: session.snapshot(), voice: voice(&cfg), ai_note: None });
                    }
                }
                note = Some("The AI's answer could not be used, so the classic reply was used.".to_string());
            }
            (Who::Player(id), Ok(c)) => {
                if let Some((reply, v)) = match_ai::parse_sub(&c.text) {
                    let mut live = state.live.lock().map_err(|e| e.to_string())?;
                    let session = live.as_mut().ok_or("no match is being played")?;
                    let tone = match_ai::tone_or(v.tone, &plain);
                    let line = match v.ask {
                        Ask::WarmUp => session.command(MatchCommand::WarmUp { player: id, on: true }).map(|x| x.0).unwrap_or_default(),
                        Ask::SitDown => session.command(MatchCommand::WarmUp { player: id, on: false }).map(|x| x.0).unwrap_or_default(),
                        Ask::Brief => {
                            session.command(MatchCommand::Brief { player: id, shout: tone, lift: match_ai::sub_lift(&v) }).map(|x| x.0).unwrap_or_else(|e| e)
                        }
                        _ => String::new(),
                    };
                    let mut said = tt::Said { speaker: Some(name.clone()), text: reply };
                    let bad = with_career(&state, |w, c, _| {
                        Ok(fsw_core::talk::grounding::verify(w, c, &format!("{}\n{}", req.system, req.user), &said.text).err().unwrap_or_default())
                    })?;
                    if !bad.is_empty() {
                        said.text = fsw_core::talk::grounding::strip(&said.text, &bad);
                    }
                    if said.text.is_empty() {
                        said.text = "[nods]".into();
                    }
                    let bench_now = with_career(&state, |w, c, _| Ok(bench::bench(w, c, session)))?;
                    with_career(&state, |w, c, _| Ok(note_private(w, c, session, Listener::Sub(id), &plain)))?;
                    return Ok(BenchReply { said, line, ask: v.ask, bench: bench_now, snapshot: session.snapshot(), voice: voice(&cfg), ai_note: None });
                }
                note = Some("The AI's answer could not be read, so the classic rules decided.".to_string());
            }
            (_, Err(e)) => note = Some(format!("Classic rules used: {e}.")),
            _ => {}
        }
    }
    let (said_classic, name, line, asked, req, bench_now, snapshot) = {
        let mut live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_mut().ok_or("no match is being played")?;
        let name = with_career(&state, |w, c, _| Ok(talk::name(w, c, who)))?;
        let (classic, line, asked, facts) = match who {
            Who::Staff(id) => {
                let (classic, facts) = with_career(&state, |w, c, _| {
                    let role = w.staff.iter().find(|s| s.id == id && s.club_id == Some(c.club_id)).map(|s| s.role).ok_or("he is not on your staff")?;
                    let topic = bench::read_topic(&plain, role);
                    let mut facts = bench::read_game_at(w, c, session, id, topic, at_frame);
                    for f in fsw_core::career::analyst::for_question(w, c, session, id, &plain, false) {
                        if !facts.contains(&f) {
                            facts.push(f);
                        }
                    }
                    let facts = bench::unsaid(facts, &history);
                    fsw_core::career::analyst::ask_for_one(w, c, id, &plain);
                    Ok((bench::staff_classic(w, id, &facts, &format!("{plain}|{}", history.len())), facts))
                })?;
                (classic, String::new(), Ask::Advice, facts)
            }
            Who::Player(id) => {
                let asked = ask_as.unwrap_or_else(|| bench::read_sub_ask(&plain));
                let tone = shout.unwrap_or_else(|| tt::read_tone(&plain));
                let classic = with_career(&state, |w, c, _| Ok(bench::sub_classic(w, c, session, id, asked, Some(tone), &plain)))?;
                let line = match asked {
                    Ask::WarmUp => session.command(MatchCommand::WarmUp { player: id, on: true })?.0,
                    Ask::SitDown => session.command(MatchCommand::WarmUp { player: id, on: false })?.0,
                    Ask::Brief => {
                        let lift = with_career(&state, |w, c, _| Ok(tt::brief_lift(w, c, session, id, tone)))?;
                        session.command(MatchCommand::Brief { player: id, shout: tone, lift })?.0
                    }
                    _ => {
                        if !session.sheets()[session.side()].bench.iter().any(|p| p.id == id) {
                            return Err("he is not on the bench".into());
                        }
                        String::new()
                    }
                };
                let facts = with_career(&state, |w, c, _| Ok(bench::sub_state(w, c, session, id)))?;
                (classic, line, asked, facts)
            }
            _ => return Err("only staff and substitutes sit on the bench".into()),
        };
        let (req, bench_now) = with_career(&state, |w, c, _| {
            match who {
                Who::Player(id) => note_private(w, c, session, Listener::Sub(id), &plain),
                Who::Staff(id) => note_private(w, c, session, Listener::Staff(id), &plain),
                _ => {}
            }
            let p = bench::bench_prompt_at_with_options(w, c, session, who, asked, &facts, &line, &plain, &history, Some(budget), history_turns, at_frame);
            Ok((Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: false }, bench::bench(w, c, session)))
        })?;
        (classic, name, line, asked, req, bench_now, session.snapshot())
    };
    let mut said = None;
    // Button presses (and AI-led turns whose model failed) word the rules'
    // outcome with the model when it is on.
    if cfg.mode != Mode::Off && !led {
        match ask(&ai, &req).await {
            Ok(c) => {
                let earlier = fsw_core::talk::fresh::theirs(&history);
                said = bench::parse_bench(&c.text, &name)
                    .map(|mut s| {
                        s.text = fsw_core::talk::fresh::new_part(&s.text, &earlier);
                        s
                    })
                    .filter(|s| !s.text.is_empty() && !fsw_core::talk::fresh::stale(&s.text, &earlier));
            }
            Err(e) => note = Some(format!("Classic reply used: {e}.")),
        }
    }
    let used_ai = said.is_some();
    let said = said.unwrap_or(tt::Said { speaker: Some(name), text: said_classic });
    let used_voice = if used_ai { voice(&cfg) } else { "classic".to_string() };
    Ok(BenchReply { said, line, ask: asked, bench: bench_now, snapshot, voice: used_voice, ai_note: note })
}

#[derive(Serialize)]
pub struct ColourReply {
    lines: Vec<fsw_core::career::teamtalk::Said>,
    ai_note: Option<String>,
}

/// A line or two of colour from the commentary team on a big moment. Empty
/// when the AI is off; the play-by-play from the rules carries on regardless.
#[tauri::command(async)]
pub async fn match_colour(state: State<'_, AppState>, ai: State<'_, AiState>, moment: fsw_core::career::colour::Moment) -> Result<ColourReply, String> {
    use fsw_core::career::colour;
    let cfg = ai.config();
    if cfg.mode == Mode::Off {
        return Ok(ColourReply { lines: Vec::new(), ai_note: None });
    }
    let (req, names) = {
        let live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_ref().ok_or("no match is being played")?;
        with_career(&state, |w, c, _| {
            let (p, names) = colour::colour_prompt(w, c, session, &moment);
            Ok((Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: false }, names))
        })?
    };
    match ask(&ai, &req).await {
        Ok(c) => {
            let lines = colour::parse_colour(&c.text, &names);
            let mut live = state.live.lock().map_err(|e| e.to_string())?;
            let lines = match live.as_mut() {
                Some(session) => colour::keep_fresh(session, lines),
                None => lines,
            };
            Ok(ColourReply { lines, ai_note: None })
        }
        Err(e) => Ok(ColourReply { lines: Vec::new(), ai_note: Some(e) }),
    }
}
