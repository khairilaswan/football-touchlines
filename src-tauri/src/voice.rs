//! Local AI voice (U3): settings, installs, and reading lines aloud.
//!
//! The game rules decide who says what and how (`fsw_core::talk::speech`);
//! this file turns each checked sentence into sound with the chosen engine,
//! keeps a cache of spoken sentences, and gives the voice priority over the
//! image studio on the graphics card. The frontend plays the clips one after
//! another (the first is heard while the next is made) and shows the words
//! as it goes: subtitles are always on, and a failed clip just stays silent.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use fsw_ai::hardware::{self, Hardware};
use fsw_ai::voice::{self, Speak, VoiceAdvice, VoiceCatalogue, VoiceConfig, VoiceEngine, VoiceStatus, Voices};
use fsw_ai::Mode;
use fsw_core::talk::speech::{self, Line, VoiceProfile};
use fsw_core::talk::Who;
use serde::Serialize;
use tauri::{Emitter, Manager, State};

use super::{with_career, AppState};
use crate::ai::AiState;

/// Sentences being made on the graphics card right now. Pictures wait for
/// them (voice first, see [`wait_for_voice`]).
static ON_GPU: AtomicUsize = AtomicUsize::new(0);

struct OnGpu;

impl OnGpu {
    fn start(engine: VoiceEngine) -> Option<OnGpu> {
        (engine == VoiceEngine::Chatterbox).then(|| {
            ON_GPU.fetch_add(1, Ordering::SeqCst);
            OnGpu
        })
    }
}

impl Drop for OnGpu {
    fn drop(&mut self) {
        ON_GPU.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Holds a picture back while someone is speaking (at most `max`), so the
/// voice never stutters because the image studio took the graphics card.
pub(crate) async fn wait_for_voice(max: Duration) {
    let until = std::time::Instant::now() + max;
    while ON_GPU.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

/// Pictures drawn on this PC that sent the voice server away, and how it
/// ran before (device, voice input), to start it again afterwards.
static PAUSED: AtomicUsize = AtomicUsize::new(0);
static RESUME: Mutex<Option<(String, bool)>> = Mutex::new(None);

/// Held while a picture draws on this PC. The voice server (Chatterbox and
/// Whisper) keeps several GB on the graphics card even when quiet, which is
/// enough to stop a big edit model on a 16 GB card, so it steps aside for
/// the picture and starts again once the last picture is done. Lines spoken
/// meanwhile use the built-in voice.
pub(crate) struct VoicePause {
    voices: Arc<tauri::async_runtime::Mutex<Voices>>,
}

impl VoiceState {
    /// Lets a line being spoken finish (voice first), then frees the
    /// graphics card for a picture.
    pub(crate) async fn pause_for_picture(&self) -> VoicePause {
        wait_for_voice(Duration::from_secs(20)).await;
        let mut voices = self.voices.lock().await;
        PAUSED.fetch_add(1, Ordering::SeqCst);
        // Create the RAII guard immediately so cancellation during stop() still decrements PAUSED.
        let guard = VoicePause { voices: self.voices.clone() };
        if let Some((dev, stt)) = voices.launched().filter(|(d, _)| d == "cuda") {
            *RESUME.lock().unwrap() = Some((dev, stt));
            voices.stop().await;
        }
        guard
    }
}

/// A picture is being drawn and the voice server is away for it.
pub(crate) fn paused_for_picture() -> bool {
    PAUSED.load(Ordering::SeqCst) > 0
}

impl Drop for VoicePause {
    fn drop(&mut self) {
        if PAUSED.fetch_sub(1, Ordering::SeqCst) != 1 {
            return;
        }
        let voices = self.voices.clone();
        tauri::async_runtime::spawn(async move {
            // A short wait, so a queue of portraits does not start and stop
            // the server between every picture.
            tokio::time::sleep(Duration::from_secs(5)).await;
            let mut voices = voices.lock().await;
            // Another picture may have started in the meantime; it keeps
            // the card, and this runs again when it ends.
            if PAUSED.load(Ordering::SeqCst) > 0 {
                return;
            }
            let Some((dev, stt)) = RESUME.lock().unwrap().take() else { return };
            let _ = voices.start(&dev, stt).await;
        });
    }
}

pub struct VoiceState {
    dir: PathBuf,
    config: Mutex<VoiceConfig>,
    voices: Arc<tauri::async_runtime::Mutex<Voices>>,
    http: reqwest::Client,
    /// Sentences waiting to be spoken, by cache key.
    pending: Mutex<HashMap<String, (VoiceEngine, Speak)>>,
    hardware: Mutex<Option<Hardware>>,
    /// Cache writes since the last tidy.
    writes: AtomicUsize,
}

impl VoiceState {
    pub fn new(dir: PathBuf) -> VoiceState {
        let cat = VoiceCatalogue::load(&dir);
        VoiceState {
            config: Mutex::new(VoiceConfig::load(&dir)),
            voices: Arc::new(tauri::async_runtime::Mutex::new(Voices::new(&dir, cat))),
            http: reqwest::Client::new(),
            pending: Mutex::new(HashMap::new()),
            hardware: Mutex::new(None),
            writes: AtomicUsize::new(0),
            dir,
        }
    }

    pub fn config(&self) -> VoiceConfig {
        self.config.lock().map(|c| c.clone()).unwrap_or_default()
    }

    fn hardware(&self) -> Hardware {
        let mut h = self.hardware.lock().unwrap();
        h.get_or_insert_with(hardware::detect).clone()
    }

    fn cache_dir(&self) -> PathBuf {
        self.dir.join("ai").join("voice").join("cache")
    }

    pub async fn shutdown(&self) {
        self.voices.lock().await.stop().await;
    }
}

#[derive(Serialize)]
pub struct VoiceSettings {
    config: VoiceConfig,
    catalogue: VoiceCatalogue,
    status: VoiceStatus,
    hardware: Hardware,
    advice: VoiceAdvice,
    /// Space the cache of spoken lines takes, in MB.
    cache_mb: u64,
}

/// Graphics memory the local text model takes (0 when it is online or off).
fn llm_gb(ai: &AiState) -> f64 {
    let cfg = ai.config();
    if cfg.mode != Mode::Local {
        return 0.0;
    }
    cfg.local_model.as_deref().and_then(|m| ai.catalogue().model(m)).map(|m| m.size_gb + 1.0).unwrap_or(0.0)
}

async fn settings(v: &VoiceState, ai: &AiState) -> VoiceSettings {
    let hardware = v.hardware();
    let (status, catalogue) = {
        let mut voices = v.voices.lock().await;
        (voices.status(&v.http).await, voices.catalogue().clone())
    };
    let advice = voice::recommend(&hardware, llm_gb(ai), catalogue.chatterbox.min_vram_gb);
    VoiceSettings { config: v.config(), catalogue, status, hardware, advice, cache_mb: voice::folder_size(&v.cache_dir()) / (1024 * 1024) }
}

fn nvidia(hw: &Hardware) -> bool {
    hw.gpu.as_deref().is_some_and(|g| {
        let g = g.to_ascii_lowercase();
        g.contains("nvidia") || g.contains("geforce") || g.contains("rtx")
    })
}

/// The device Chatterbox runs on, for "auto".
fn device(cfg: &VoiceConfig, hw: &Hardware) -> String {
    match cfg.device.as_str() {
        "cuda" | "mps" | "cpu" => cfg.device.clone(),
        _ if nvidia(hw) => "cuda".into(),
        _ if hw.unified => "mps".into(),
        _ => "cpu".into(),
    }
}

#[tauri::command(async)]
pub async fn voice_settings(v: State<'_, VoiceState>, ai: State<'_, AiState>) -> Result<VoiceSettings, String> {
    Ok(settings(&v, &ai).await)
}

/// Just the settings (cheap: no status checks), for the match crowd and the chat.
#[tauri::command(async)]
pub fn voice_config(v: State<'_, VoiceState>) -> VoiceConfig {
    v.config()
}

#[tauri::command(async)]
pub async fn voice_save(v: State<'_, VoiceState>, ai: State<'_, AiState>, config: VoiceConfig) -> Result<VoiceSettings, String> {
    config.save(&v.dir).map_err(|e| format!("Could not save the voice settings: {e}"))?;
    let old = v.config();
    *v.config.lock().unwrap() = config.clone();
    let needs_server = config.engine == VoiceEngine::Chatterbox || config.voice_input;
    let restart = old.device != config.device || old.voice_input != config.voice_input;
    {
        let mut voices = v.voices.lock().await;
        if !needs_server || restart {
            voices.stop().await;
        }
        if needs_server && (voices.chatterbox_installed() || voices.whisper_installed()) {
            let dev = device(&config, &v.hardware());
            let stt = config.voice_input && voices.whisper_installed();
            voices.start(&dev, stt).await?;
        }
    }
    Ok(settings(&v, &ai).await)
}

#[derive(Clone, Serialize)]
struct Progress {
    label: String,
    done: u64,
    total: Option<u64>,
}

/// Downloads an engine: "builtin", "chatterbox" (also the built-in voice,
/// which makes each person's reference clip) or "whisper" (voice input).
#[tauri::command(async)]
pub async fn voice_install(app: tauri::AppHandle, v: State<'_, VoiceState>, ai: State<'_, AiState>, what: String) -> Result<VoiceSettings, String> {
    let hw = v.hardware();
    let platform = hw.platform();
    let report = move |label: &str, done: u64, total: Option<u64>| {
        let _ = app.emit("voice-progress", Progress { label: label.to_string(), done, total });
    };
    let cfg = v.config();
    let dev = device(&cfg, &hw);
    {
        let mut voices = v.voices.lock().await;
        match what.as_str() {
            "builtin" => voices.install_builtin(&v.http, &platform, &report).await?,
            "chatterbox" => {
                voices.install_builtin(&v.http, &platform, &report).await?;
                voices.stop().await;
                voices.install_python(&v.http, &platform, &dev, true, false, &report).await?;
            }
            "whisper" => {
                voices.stop().await;
                voices.install_python(&v.http, &platform, &dev, false, true, &report).await?;
            }
            _ => return Err("unknown voice engine".into()),
        }
    }
    let config = {
        let mut c = v.config.lock().unwrap();
        match what.as_str() {
            "builtin" if c.engine == VoiceEngine::Off => c.engine = VoiceEngine::Builtin,
            "chatterbox" => c.engine = VoiceEngine::Chatterbox,
            "whisper" => c.voice_input = true,
            _ => {}
        }
        c.clone()
    };
    config.save(&v.dir).map_err(|e| e.to_string())?;
    if what != "builtin" {
        let mut voices = v.voices.lock().await;
        let stt = config.voice_input && voices.whisper_installed();
        voices.start(&dev, stt).await?;
    }
    Ok(settings(&v, &ai).await)
}

#[tauri::command(async)]
pub async fn voice_remove(v: State<'_, VoiceState>, ai: State<'_, AiState>, what: String) -> Result<VoiceSettings, String> {
    v.voices.lock().await.remove(&what).await?;
    {
        let mut c = v.config.lock().unwrap();
        if (what == "builtin" && c.engine == VoiceEngine::Builtin) || (what == "python" && c.engine == VoiceEngine::Chatterbox) {
            c.engine = VoiceEngine::Off;
        }
        if what == "python" {
            c.voice_input = false;
        }
        let _ = c.save(&v.dir);
    }
    Ok(settings(&v, &ai).await)
}

#[tauri::command(async)]
pub async fn voice_restart(v: State<'_, VoiceState>, ai: State<'_, AiState>) -> Result<VoiceSettings, String> {
    let cfg = v.config();
    let dev = device(&cfg, &v.hardware());
    {
        let mut voices = v.voices.lock().await;
        voices.stop().await;
        let stt = cfg.voice_input && voices.whisper_installed();
        voices.start(&dev, stt).await?;
    }
    Ok(settings(&v, &ai).await)
}

#[tauri::command(async)]
pub async fn voice_clear_cache(v: State<'_, VoiceState>, ai: State<'_, AiState>) -> Result<VoiceSettings, String> {
    let dir = v.cache_dir();
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(settings(&v, &ai).await)
}

// ------------------------------------------------------------------ lines

/// One sentence to fetch with `voice_clip`.
#[derive(Serialize)]
pub struct Clip {
    key: String,
    text: String,
}

/// A line to play: the clips in order and how to play them.
#[derive(Serialize)]
pub struct Utterance {
    speaker: String,
    who: String,
    tone: String,
    room: String,
    /// Pitch shift while playing, in cents.
    pitch: i32,
    pause_ms: u32,
    /// Someone chipping in: may start over the end of the line before.
    cuts_in: bool,
    clips: Vec<Clip>,
    profile: VoiceProfile,
    /// How it is read, after the game clamped the tone to the person.
    delivery: speech::Delivery,
    engine: VoiceEngine,
    /// The player's settings, so the frontend needs no extra call.
    volume: f32,
    barge_in: bool,
}

fn key_of(engine: VoiceEngine, s: &Speak) -> String {
    let id = format!(
        "{engine:?}|{}|{}|{:.2}|{:.2}|{:.2}|{}|{:?}|{}",
        s.speaker,
        s.english,
        s.speed,
        s.emotion,
        s.guidance,
        if engine == VoiceEngine::Builtin { 0 } else { s.seed },
        s.sound,
        s.text
    );
    let h = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

/// Turns a line into clips and remembers how to make each one. `area` is
/// the part of the game it comes from (each has its own switch in Options).
fn plan(v: &VoiceState, mut line: Line, area: &str) -> Option<Utterance> {
    let cfg = v.config();
    if !cfg.area_on(area) {
        return None;
    }
    // Match day stays light on the graphics card: the built-in voice runs on
    // the processor (installing Chatterbox always installs it too).
    let engine = if cfg.engine == VoiceEngine::Chatterbox && cfg.match_light && VoiceConfig::match_day(area) { VoiceEngine::Builtin } else { cfg.engine };
    if cfg.short_lines {
        line.sentences.truncate(1);
    }
    let mut pending = v.pending.lock().ok()?;
    if pending.len() > 400 {
        pending.clear();
    }
    let clips = line
        .sentences
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let s = Speak {
                text: text.clone(),
                speaker: line.voice.speaker,
                english: line.voice.english.clone(),
                // The pitch shift while playing also speeds the clip up (or
                // slows it); the engine reads at the opposite rate to keep the pace.
                speed: line.delivery.speed / 2f32.powf(line.voice.pitch as f32 / 1200.0),
                emotion: line.delivery.emotion,
                guidance: line.delivery.guidance,
                seed: line.voice.seed,
                sound: if i == 0 { line.delivery.sound.clone() } else { None },
            };
            let key = key_of(engine, &s);
            pending.insert(key.clone(), (engine, s));
            Clip { key, text: text.clone() }
        })
        .collect();
    Some(Utterance {
        speaker: line.voice.name.clone(),
        who: line.voice.key.clone(),
        tone: line.delivery.tone.clone(),
        room: if cfg.effects { line.room.clone() } else { "none".into() },
        pitch: line.voice.pitch,
        pause_ms: line.delivery.pause_ms,
        cuts_in: line.cuts_in,
        clips,
        profile: line.voice,
        delivery: line.delivery,
        engine,
        volume: cfg.volume.clamp(0.0, 1.0),
        barge_in: cfg.barge_in,
    })
}

/// The line at `turn` of a conversation, ready to play (None: nothing to read,
/// or the voice is off for this kind of talk).
#[tauri::command(async)]
pub fn voice_turn(state: State<AppState>, v: State<VoiceState>, conv: u32, turn: usize) -> Result<Option<Utterance>, String> {
    let cfg = v.config();
    if cfg.engine == VoiceEngine::Off {
        return Ok(None);
    }
    let line = with_career(&state, |w, c, _| {
        let Some(conv) = c.talk.conversations.iter().find(|x| x.id == conv) else { return Ok(None) };
        Ok(speech::turn_line(w, c, conv, turn).map(|l| (l, conv_area(conv))))
    })?;
    Ok(line.and_then(|(l, area)| plan(&v, l, area)))
}

/// Which switch in Options covers a conversation.
fn conv_area(conv: &fsw_core::talk::chat::Conversation) -> &'static str {
    use fsw_core::talk::chat::Kind;
    if conv.presser.is_some() || matches!(conv.kind, Kind::Press { .. }) {
        "press"
    } else if conv.room.is_some() || matches!(conv.kind, Kind::Team) {
        "meetings"
    } else {
        "chats"
    }
}

/// The lines of a scene, ready to play in order (team talks, touchline
/// shouts and the answers, the bench, the officials, the assistant,
/// Kickfeed). Lines nobody says (narration) and switched-off parts give
/// nothing; your own lines only when "your own voice" is on.
#[tauri::command(async)]
pub fn voice_say(
    state: State<AppState>,
    v: State<VoiceState>,
    area: String,
    lines: Vec<speech::SayLine>,
    room: Option<String>,
) -> Result<Vec<Utterance>, String> {
    let cfg = v.config();
    if !cfg.area_on(&area) {
        return Ok(Vec::new());
    }
    let room = room.unwrap_or_else(|| "none".into());
    // The assistant needs no career (it can speak on the title screen too).
    if lines.iter().all(|l| l.persona.is_some()) {
        return Ok(lines.iter().filter_map(|l| speech::say_line_alone(l, &room)).filter_map(|l| plan(&v, l, &area)).collect());
    }
    let ready = with_career(&state, |w, c, _| {
        Ok(lines
            .iter()
            .take(12)
            .filter(|l| cfg.own_voice || !(l.who == Some(Who::User) || l.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("you"))))
            .filter_map(|l| speech::say_line(w, c, l, &room))
            .collect::<Vec<_>>())
    })?;
    Ok(ready.into_iter().filter_map(|l| plan(&v, l, &area)).collect())
}

/// Any person's line (the voice test page, the bench, the touchline).
#[tauri::command(async)]
pub fn voice_line(
    state: State<AppState>,
    v: State<VoiceState>,
    who: Who,
    text: String,
    tone: Option<String>,
    pace: Option<String>,
    room: Option<String>,
    area: Option<String>,
) -> Result<Option<Utterance>, String> {
    let line = with_career(&state, |w, c, _| Ok(speech::line_for(w, c, who, &text, tone.as_deref(), pace.as_deref(), room.as_deref().unwrap_or("office"))))?;
    Ok(line.and_then(|l| plan(&v, l, area.as_deref().unwrap_or("test"))))
}

/// One sentence as WAV bytes: from the cache, or made now.
#[tauri::command(async)]
pub async fn voice_clip(v: State<'_, VoiceState>, key: String) -> Result<tauri::ipc::Response, String> {
    if !key.chars().all(|c| c.is_ascii_hexdigit()) || key.len() != 16 {
        return Err("bad clip".into());
    }
    let file = v.cache_dir().join(format!("{key}.wav"));
    if let Ok(bytes) = tokio::fs::read(&file).await {
        return Ok(tauri::ipc::Response::new(bytes));
    }
    let (engine, s) = v.pending.lock().map_err(|e| e.to_string())?.get(&key).cloned().ok_or("This line is no longer waiting to be spoken.")?;
    let cfg = v.config();
    let (bytes, cache) = render(&v, &cfg, engine, &s).await?;
    if cache {
        let _ = tokio::fs::create_dir_all(v.cache_dir()).await;
        let _ = tokio::fs::write(&file, &bytes).await;
        if v.writes.fetch_add(1, Ordering::SeqCst) % 40 == 39 {
            tidy(&v.cache_dir(), u64::from(cfg.cache_mb) * 1024 * 1024);
        }
    }
    Ok(tauri::ipc::Response::new(bytes))
}

/// Makes one sentence. Chatterbox or a server that fails falls back to the
/// built-in voice when it is installed (not cached, so the better voice is
/// tried again next time).
async fn render(v: &VoiceState, cfg: &VoiceConfig, engine: VoiceEngine, s: &Speak) -> Result<(Vec<u8>, bool), String> {
    let timeout = Duration::from_secs(cfg.timeout_secs.max(5));
    let first = match engine {
        VoiceEngine::Off => return Err("The voice is off.".into()),
        VoiceEngine::Builtin => return v.voices.lock().await.speak_builtin(s, cfg.threads).await.map(|b| (b, true)),
        VoiceEngine::Chatterbox => {
            let _gpu = OnGpu::start(engine);
            let mut voices = v.voices.lock().await;
            let reference = voices.reference(s.speaker, &s.english, cfg.threads).await;
            voices.speak_chatterbox(&v.http, s, reference.as_deref(), timeout).await
        }
        VoiceEngine::Server => voice::speak_server(&v.http, cfg, s).await,
    };
    match first {
        Ok(b) => Ok((b, true)),
        Err(e) => {
            let voices = v.voices.lock().await;
            if voices.builtin_installed() {
                let mut plain = s.clone();
                plain.sound = None;
                voices.speak_builtin(&plain, cfg.threads).await.map(|b| (b, false)).map_err(|_| e)
            } else {
                Err(e)
            }
        }
    }
}

/// Keeps the cache under its size: oldest clips go first.
fn tidy(dir: &Path, max: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> =
        entries.flatten().filter_map(|e| e.metadata().ok().map(|m| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))).collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort_by_key(|f| f.0);
    for (_, len, path) in files {
        if total <= max {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}

/// Voice input: a recording (WAV, base64) in, the words out.
#[tauri::command(async)]
pub async fn voice_listen(v: State<'_, VoiceState>, wav: String) -> Result<String, String> {
    let cfg = v.config();
    if !cfg.voice_input {
        return Err("Voice input is off. Turn it on in Options > Voice and sound.".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(wav.as_bytes()).map_err(|e| e.to_string())?;
    let mut voices = v.voices.lock().await;
    if !voices.running() {
        if paused_for_picture() {
            return Err("Voice input is resting while a picture is drawn. Type your answer, or try again when the picture is done.".into());
        }
        let dev = device(&cfg, &v.hardware());
        voices.start(&dev, true).await?;
    }
    let lang = cfg.input_language.clone();
    let mut last = String::new();
    // The model may still be loading just after the game starts.
    for _ in 0..40 {
        match voices.listen(&v.http, &bytes, &lang).await {
            Ok(t) => return Ok(t),
            Err(e) if e.contains("still") => {
                last = e;
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

// ------------------------------------------------------------------ test page

#[derive(Serialize)]
pub struct VoicePerson {
    who: Who,
    name: String,
    role: String,
    profile: VoiceProfile,
}

/// People at the club (and a few reporters and agents), with their voices,
/// for the Developer Studio's voice page.
#[tauri::command(async)]
pub fn voice_people(state: State<AppState>, query: Option<String>) -> Result<Vec<VoicePerson>, String> {
    with_career(&state, |w, c, _| {
        let q = query.unwrap_or_default().to_lowercase();
        let club = c.club_id;
        let mut out: Vec<(Who, String)> = Vec::new();
        if let Some(o) = w.club(club).map(|cl| cl.owner_id) {
            out.push((Who::Owner(o), "Owner".into()));
        }
        out.extend(w.staff.iter().filter(|s| s.club_id == Some(club)).map(|s| (Who::Staff(s.id), s.role.title().to_string())));
        out.extend(w.squad(club).map(|p| (Who::Player(p.id), "Player".to_string())));
        out.extend(w.journalists.iter().take(6).map(|j| (Who::Journalist(j.id), "Reporter".to_string())));
        out.extend(w.agents.iter().take(4).map(|a| (Who::Agent(a.id), "Agent".to_string())));
        Ok(out
            .into_iter()
            .map(|(who, role)| {
                let profile = speech::profile(w, c, who);
                VoicePerson { who, name: profile.name.clone(), role, profile }
            })
            .filter(|p| {
                q.is_empty() || p.name.to_lowercase().contains(&q) || p.profile.accent.to_lowercase().contains(&q) || p.role.to_lowercase().contains(&q)
            })
            .take(80)
            .collect())
    })
}

/// Starts the voice server at launch when the settings use it, so the model
/// is loaded before the first chat.
pub fn init(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let v = app.state::<VoiceState>();
        let cfg = v.config();
        if cfg.engine == VoiceEngine::Chatterbox || cfg.voice_input {
            let dev = device(&cfg, &v.hardware());
            let mut voices = v.voices.lock().await;
            if voices.chatterbox_installed() || voices.whisper_installed() {
                let stt = cfg.voice_input && voices.whisper_installed();
                let _ = voices.start(&dev, stt).await;
            }
        }
    });
}
