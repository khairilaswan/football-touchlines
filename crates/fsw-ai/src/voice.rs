//! Local AI voice (U3): reads checked words aloud on this PC.
//!
//! Three engines, all optional:
//!
//! * **Built-in** (Kokoro 82M run by sherpa-onnx): small, fast, on the
//!   processor. Downloaded from GitHub like the AI and picture engines. Each
//!   line is one short run of the engine, so nothing stays in memory.
//! * **Chatterbox**: expressive speech with an emotion control. The game
//!   downloads `uv`, makes its own Python in the voice folder, installs
//!   Chatterbox and runs a small local server (`fsw_voice_server.py`). Each
//!   person's voice comes from a reference clip the built-in engine makes from
//!   its stock voices, so nobody real is copied.
//! * **Server**: any speech server with an OpenAI-style `/v1/audio/speech`
//!   address (for testing Orpheus and others).
//!
//! The voice never decides anything: it only reads text the game has already
//! checked. Every failure returns an error and the game shows the words alone
//! (subtitles are always on).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

use crate::hardware::Hardware;
use crate::local::{download, find, Progress};

const BUILT_IN: &str = include_str!("../data/voice-catalogue.json");
/// The local voice server, written into the voice folder on install.
pub const SERVER_SCRIPT: &str = include_str!("../data/fsw_voice_server.py");
/// setuptools 81 removed pkg_resources, which Chatterbox's watermark library needs.
const SETUPTOOLS: &str = "setuptools<81";
/// Marker written once an install has the setuptools Chatterbox needs.
const REPAIR: &str = "chatterbox-setuptools";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum VoiceEngine {
    /// Words only.
    #[default]
    Off,
    /// Kokoro through sherpa-onnx.
    Builtin,
    /// Chatterbox through the local Python server.
    Chatterbox,
    /// A speech server the player runs.
    Server,
}

/// The player's voice settings, saved as `voice.json` beside `ai.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VoiceConfig {
    pub engine: VoiceEngine,
    /// Voice volume, 0 to 1.
    pub volume: f32,
    /// Read one-to-one chats aloud.
    pub chats: bool,
    /// Read meetings aloud (several voices).
    pub meetings: bool,
    /// Read press conferences aloud (the reporters' questions too).
    pub press: bool,
    /// The assistant reads its answers aloud, in its personality's voice.
    pub assistant: bool,
    /// Dressing-room team talks: your words and each player's answer.
    pub team_talks: bool,
    /// Touchline shouts, players shouting back, and the officials and other bench.
    pub touchline: bool,
    /// Chats with the bench during a match.
    pub bench: bool,
    /// Kickfeed: a play button on posts and comments reads them out.
    pub kickfeed: bool,
    /// Your own lines (team talks, the touchline) in your own voice.
    pub own_voice: bool,
    /// Weak PCs: only the first sentence of each line is read.
    pub short_lines: bool,
    /// On match day, use the built-in voice (on the processor) even when
    /// Chatterbox is picked, so the graphics card stays free for the match.
    pub match_light: bool,
    /// Room echo and the phone line.
    pub effects: bool,
    /// Stop talking as soon as the player starts typing or sends a line.
    pub barge_in: bool,
    /// The crowd at matches.
    pub crowd: bool,
    pub crowd_volume: f32,
    /// Chatterbox: "auto", "cuda", "mps" or "cpu".
    pub device: String,
    /// Built-in engine: processor threads.
    pub threads: u32,
    /// Server engine: base address (".../v1" or the server root), model and voices to share out.
    pub server_url: String,
    pub server_model: String,
    pub server_voices: String,
    /// Server engine: put sound tags (`<sigh>`) in the text, for Orpheus.
    pub server_tags: bool,
    /// Voice input (faster-whisper) when installed.
    pub voice_input: bool,
    /// Language for voice input ("" = detect).
    pub input_language: String,
    /// Biggest the cache of spoken lines may grow, in MB.
    pub cache_mb: u32,
    /// Seconds to wait for one sentence before giving up on it.
    pub timeout_secs: u64,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        VoiceConfig {
            engine: VoiceEngine::Off,
            volume: 0.9,
            chats: true,
            meetings: true,
            press: true,
            assistant: true,
            team_talks: true,
            touchline: true,
            bench: true,
            kickfeed: false,
            own_voice: true,
            short_lines: false,
            match_light: true,
            effects: true,
            barge_in: true,
            crowd: true,
            crowd_volume: 0.5,
            device: "auto".into(),
            threads: 2,
            server_url: "http://127.0.0.1:5005/v1".into(),
            server_model: "orpheus".into(),
            server_voices: "tara, leo, dan, zac, leah, mia, jess, zoe".into(),
            server_tags: true,
            voice_input: false,
            input_language: String::new(),
            cache_mb: 300,
            timeout_secs: 60,
        }
    }
}

/// The parts of the game that can read lines aloud, each with its own switch.
pub const AREAS: [&str; 8] = ["chats", "meetings", "press", "assistant", "team_talks", "touchline", "bench", "kickfeed"];

impl VoiceConfig {
    /// Whether this part of the game reads lines aloud (and the voice is on).
    pub fn area_on(&self, area: &str) -> bool {
        self.engine != VoiceEngine::Off
            && match area {
                "chats" => self.chats,
                "meetings" => self.meetings,
                "press" => self.press,
                "assistant" => self.assistant,
                "team_talks" => self.team_talks,
                "touchline" => self.touchline,
                "bench" => self.bench,
                "kickfeed" => self.kickfeed,
                // The voice test page.
                "test" => true,
                _ => false,
            }
    }

    /// Match-day parts: they use the light voice when `match_light` is on.
    pub fn match_day(area: &str) -> bool {
        matches!(area, "team_talks" | "touchline" | "bench")
    }

    pub fn load(dir: &Path) -> VoiceConfig {
        std::fs::read_to_string(dir.join("voice.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("voice.json"), serde_json::to_string_pretty(self).unwrap_or_default())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sherpa {
    pub repo: String,
    pub version: String,
    pub licence: String,
    pub assets: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Kokoro {
    pub name: String,
    pub url: String,
    pub dir: String,
    pub size_mb: u32,
    pub licence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Uv {
    pub repo: String,
    pub licence: String,
    pub assets: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Chatterbox {
    pub name: String,
    pub package: String,
    pub python: String,
    pub torch: String,
    pub cuda_index: String,
    pub licence: String,
    pub min_vram_gb: f64,
    pub size_gb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Whisper {
    pub name: String,
    pub package: String,
    pub model: String,
    pub licence: String,
    pub size_gb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EngineInfo {
    pub id: VoiceEngine,
    pub name: String,
    pub licence: String,
    pub about: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VoiceCatalogue {
    pub sherpa: Sherpa,
    pub kokoro: Kokoro,
    pub uv: Uv,
    pub chatterbox: Chatterbox,
    pub whisper: Whisper,
    pub engines: Vec<EngineInfo>,
}

impl VoiceCatalogue {
    pub fn built_in() -> VoiceCatalogue {
        serde_json::from_str(BUILT_IN).expect("built-in voice catalogue is valid")
    }

    /// A `voice-catalogue.json` in the app folder replaces the built-in one
    /// (to fix a download address without a new game build).
    pub fn load(dir: &Path) -> VoiceCatalogue {
        std::fs::read_to_string(dir.join("voice-catalogue.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(VoiceCatalogue::built_in)
    }
}

/// What a line should sound like, already clamped by the game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Speak {
    pub text: String,
    /// Built-in stock voice (Kokoro speaker id).
    pub speaker: u16,
    /// "gb" or "us".
    pub english: String,
    pub speed: f32,
    /// 0.5 neutral (Chatterbox exaggeration).
    pub emotion: f32,
    pub guidance: f32,
    /// A stable number for the person.
    pub seed: u64,
    /// A non-speech sound for tag-reading engines ("sigh").
    pub sound: Option<String>,
}

/// What the PC can do, for the settings page.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VoiceStatus {
    pub builtin_installed: bool,
    pub python_installed: bool,
    pub chatterbox_installed: bool,
    pub whisper_installed: bool,
    pub server_running: bool,
    /// The local server's state: "ready", "loading…", "failed".
    pub server_stage: Option<String>,
    pub server_error: Option<String>,
    pub server_device: Option<String>,
    /// Space used in the voice folder, in MB.
    pub disk_mb: u64,
}

/// The engine this PC should use, and why.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VoiceAdvice {
    pub engine: VoiceEngine,
    pub device: String,
    pub reason: String,
}

/// Picks an engine for this PC. `llm_gb` is what the local text model takes
/// on the graphics card (0 when the AI runs online or is off).
pub fn recommend(hw: &Hardware, llm_gb: f64, min_vram_gb: f64) -> VoiceAdvice {
    let nvidia = hw.gpu.as_deref().is_some_and(|g| {
        let g = g.to_ascii_lowercase();
        g.contains("nvidia") || g.contains("geforce") || g.contains("rtx") || g.contains("quadro")
    });
    let free = hw.vram_gb.unwrap_or(0.0) - llm_gb;
    if hw.unified && hw.ram_gb >= 16.0 {
        return VoiceAdvice {
            engine: VoiceEngine::Chatterbox,
            device: "mps".into(),
            reason: format!("Apple silicon with {:.0} GB: Chatterbox runs on the chip's GPU.", hw.ram_gb),
        };
    }
    if nvidia && free >= min_vram_gb {
        return VoiceAdvice {
            engine: VoiceEngine::Chatterbox,
            device: "cuda".into(),
            reason: format!("About {free:.0} GB of graphics memory is left beside the text model: enough for Chatterbox's emotion."),
        };
    }
    let why = if nvidia {
        format!("Only about {:.0} GB of graphics memory is left beside the text model, so the light built-in voice is safer.", free.max(0.0))
    } else if hw.gpu.is_some() {
        "Chatterbox needs an NVIDIA card or Apple silicon; the built-in voice runs well on the processor.".to_string()
    } else {
        "No graphics card found; the built-in voice runs well on the processor.".to_string()
    };
    VoiceAdvice { engine: VoiceEngine::Builtin, device: "cpu".into(), reason: why }
}

/// The voice engines on this PC.
pub struct Voices {
    dir: PathBuf,
    cat: VoiceCatalogue,
    server: Option<Child>,
    port: Option<u16>,
    device: Option<String>,
    /// The running server also does voice input (Whisper).
    stt: bool,
}

impl Voices {
    pub fn new(app_dir: &Path, cat: VoiceCatalogue) -> Voices {
        Voices { dir: app_dir.join("ai").join("voice"), cat, server: None, port: None, device: None, stt: false }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn catalogue(&self) -> &VoiceCatalogue {
        &self.cat
    }

    fn sherpa_dir(&self) -> PathBuf {
        self.dir.join("sherpa")
    }

    fn kokoro_dir(&self) -> PathBuf {
        self.dir.join("models").join(&self.cat.kokoro.dir)
    }

    fn python_env(&self) -> PathBuf {
        self.dir.join("py")
    }

    fn python(&self) -> PathBuf {
        if cfg!(windows) {
            self.python_env().join("Scripts").join("python.exe")
        } else {
            self.python_env().join("bin").join("python")
        }
    }

    fn uv(&self) -> Option<PathBuf> {
        find(&self.dir.join("uv"), if cfg!(windows) { "uv.exe" } else { "uv" }, 3)
    }

    fn tts_exe(&self) -> Option<PathBuf> {
        find(&self.sherpa_dir(), if cfg!(windows) { "sherpa-onnx-offline-tts.exe" } else { "sherpa-onnx-offline-tts" }, 4)
    }

    fn marker(&self, what: &str) -> PathBuf {
        self.dir.join(format!("{what}.installed"))
    }

    pub fn builtin_installed(&self) -> bool {
        self.tts_exe().is_some() && self.kokoro_dir().join("voices.bin").exists() && self.kokoro_dir().join("tokens.txt").exists()
    }

    pub fn chatterbox_installed(&self) -> bool {
        self.python().exists() && self.marker("chatterbox").exists()
    }

    pub fn whisper_installed(&self) -> bool {
        self.python().exists() && self.marker("whisper").exists()
    }

    /// The device and voice-input setting the running server was started
    /// with, so it can be started the same way again.
    pub fn launched(&mut self) -> Option<(String, bool)> {
        if !self.running() {
            return None;
        }
        self.device.clone().map(|d| (d, self.stt))
    }

    pub fn running(&mut self) -> bool {
        match self.server.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.server = None;
                self.port = None;
                false
            }
            None => false,
        }
    }

    pub async fn status(&mut self, http: &reqwest::Client) -> VoiceStatus {
        let running = self.running();
        let health = match (running, self.port) {
            (true, Some(p)) => health(http, p).await,
            _ => None,
        };
        VoiceStatus {
            builtin_installed: self.builtin_installed(),
            python_installed: self.python().exists(),
            chatterbox_installed: self.chatterbox_installed(),
            whisper_installed: self.whisper_installed(),
            server_running: running,
            server_stage: health.as_ref().and_then(|h| h["stage"].as_str().map(String::from)),
            server_error: health.as_ref().and_then(|h| h["error"].as_str().map(String::from)),
            server_device: health.as_ref().and_then(|h| h["device"].as_str().map(String::from)).or_else(|| self.device.clone()),
            disk_mb: folder_size(&self.dir) / (1024 * 1024),
        }
    }

    // ------------------------------------------------------------ install

    /// Downloads sherpa-onnx's speech program and the Kokoro voices.
    pub async fn install_builtin(&self, http: &reqwest::Client, platform: &str, progress: Progress<'_>) -> Result<(), String> {
        tokio::fs::create_dir_all(&self.dir).await.map_err(|e| e.to_string())?;
        if self.tts_exe().is_none() {
            let s = &self.cat.sherpa;
            let asset = s.assets.get(platform).ok_or_else(|| format!("No built-in voice for {platform} yet. Try your own speech server."))?;
            let url = format!("https://github.com/{}/releases/download/{v}/sherpa-onnx-{v}-{asset}", s.repo, v = s.version);
            let file = self.dir.join("sherpa.tar.bz2");
            download(http, &url, &file, "Voice engine", progress).await?;
            let dest = self.sherpa_dir();
            let f = file.clone();
            tokio::task::spawn_blocking(move || unpack_bz2(&f, &dest)).await.map_err(|e| e.to_string())??;
            let _ = tokio::fs::remove_file(&file).await;
            let exe = self.tts_exe().ok_or("The download did not contain the speech program.")?;
            executable(&exe);
        }
        if !self.builtin_installed() {
            let file = self.dir.join("kokoro.tar.bz2");
            download(http, &self.cat.kokoro.url, &file, &self.cat.kokoro.name, progress).await?;
            let dest = self.dir.join("models");
            let f = file.clone();
            tokio::task::spawn_blocking(move || unpack_bz2(&f, &dest)).await.map_err(|e| e.to_string())??;
            let _ = tokio::fs::remove_file(&file).await;
            if !self.builtin_installed() {
                return Err("The voices download was not complete. Try again.".into());
            }
        }
        Ok(())
    }

    async fn install_uv(&self, http: &reqwest::Client, platform: &str, progress: Progress<'_>) -> Result<PathBuf, String> {
        if let Some(uv) = self.uv() {
            return Ok(uv);
        }
        let asset = self.cat.uv.assets.get(platform).ok_or_else(|| format!("Chatterbox cannot be installed on {platform} by the game."))?;
        let url = format!("https://github.com/{}/releases/latest/download/{asset}", self.cat.uv.repo);
        let file = self.dir.join(asset);
        download(http, &url, &file, "Python installer (uv)", progress).await?;
        let dest = self.dir.join("uv");
        let f = file.clone();
        tokio::task::spawn_blocking(move || crate::local::unpack(&f, &dest)).await.map_err(|e| e.to_string())??;
        let _ = tokio::fs::remove_file(&file).await;
        let uv = self.uv().ok_or("The download did not contain uv.")?;
        executable(&uv);
        Ok(uv)
    }

    /// Installs Chatterbox (and/or voice input) into the game's own Python.
    /// `device` picks the PyTorch build: "cuda" gets NVIDIA's.
    pub async fn install_python(
        &self,
        http: &reqwest::Client,
        platform: &str,
        device: &str,
        chatterbox: bool,
        whisper: bool,
        progress: Progress<'_>,
    ) -> Result<(), String> {
        tokio::fs::create_dir_all(&self.dir).await.map_err(|e| e.to_string())?;
        let uv = self.install_uv(http, platform, progress).await?;
        let log = self.dir.join("install-log.txt");
        let _ = std::fs::write(&log, "");
        let c = &self.cat.chatterbox;
        if !self.python().exists() {
            self.run_uv(&uv, &["venv".into(), path_arg(&self.python_env()), "--python".into(), c.python.clone()], "Making Python", progress, &log).await?;
        }
        let py = path_arg(&self.python());
        if chatterbox && !self.chatterbox_installed() {
            // Chatterbox pins an older PyTorch with no build for the newest
            // cards; the override takes the version the catalogue names.
            let overrides = self.dir.join("overrides.txt");
            std::fs::write(&overrides, format!("torch=={t}\ntorchaudio=={t}\n", t = c.torch)).map_err(|e| e.to_string())?;
            let mut args: Vec<String> = vec!["pip".into(), "install".into(), "--python".into(), py.clone(), "--override".into(), path_arg(&overrides)];
            if device == "cuda" {
                args.extend(["--extra-index-url".into(), c.cuda_index.clone(), "--index-strategy".into(), "unsafe-best-match".into()]);
            }
            // Chatterbox's watermark library still imports pkg_resources,
            // which setuptools 81 dropped; without it the model will not load.
            args.extend([c.package.clone(), "numpy<2".into(), SETUPTOOLS.into()]);
            self.run_uv_retrying(&uv, &args, "Installing Chatterbox", progress, &log).await?;
            std::fs::write(self.marker("chatterbox"), &c.package).map_err(|e| e.to_string())?;
            let _ = std::fs::write(self.marker(REPAIR), SETUPTOOLS);
        }
        if whisper && !self.whisper_installed() {
            let args: Vec<String> = vec!["pip".into(), "install".into(), "--python".into(), py, self.cat.whisper.package.clone()];
            self.run_uv_retrying(&uv, &args, "Installing voice input", progress, &log).await?;
            std::fs::write(self.marker("whisper"), &self.cat.whisper.package).map_err(|e| e.to_string())?;
        }
        std::fs::write(self.dir.join("fsw_voice_server.py"), SERVER_SCRIPT).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Big installs go again (up to three tries) when the network drops:
    /// finished downloads stay in the cache, so each try picks up from there.
    async fn run_uv_retrying(&self, uv: &Path, args: &[String], label: &str, progress: Progress<'_>, log: &Path) -> Result<(), String> {
        let mut last = String::new();
        for attempt in 1..=3 {
            let shown = if attempt == 1 { label.to_string() } else { format!("{label} (try {attempt} of 3)") };
            match self.run_uv(uv, args, &shown, progress, log).await {
                Ok(()) => return Ok(()),
                Err(e) if network_error(&e) => last = e,
                Err(e) => return Err(e),
            }
        }
        Err(last)
    }

    async fn run_uv(&self, uv: &Path, args: &[String], label: &str, progress: Progress<'_>, log: &Path) -> Result<(), String> {
        let mut cmd = Command::new(uv);
        cmd.args(args).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
        self.env(&mut cmd);
        no_window(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| format!("Could not start the Python installer: {e}"))?;
        let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
        let mut tail: Vec<String> = Vec::new();
        let mut seen = 0u64;
        while let Ok(Some(line)) = lines.next_line().await {
            seen += 1;
            let _ = append(log, &line);
            let short: String = line.chars().take(90).collect();
            progress(&format!("{label}: {short}"), seen, None);
            tail.push(line);
            if tail.len() > 6 {
                tail.remove(0);
            }
        }
        let status = child.wait().await.map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("{label} failed: {}. The full log is in {}.", tail.join(" | "), log.display()));
        }
        Ok(())
    }

    /// Keeps Python, its downloads and the voice model files inside the
    /// voice folder, so removing it removes everything.
    fn env(&self, cmd: &mut Command) {
        cmd.env("UV_CACHE_DIR", self.dir.join("cache"))
            .env("UV_PYTHON_INSTALL_DIR", self.dir.join("python"))
            .env("HF_HOME", self.dir.join("hf"))
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUNBUFFERED", "1")
            // PyTorch for NVIDIA is one 3 GB file: uv's 30 second default
            // gives up on slower lines. Fewer downloads at once give each more of the line.
            .env("UV_HTTP_TIMEOUT", "900")
            .env("UV_HTTP_RETRIES", "5")
            .env("UV_CONCURRENT_DOWNLOADS", "2");
    }

    /// Removes everything the voice engines downloaded.
    pub async fn remove(&mut self, what: &str) -> Result<(), String> {
        self.stop().await;
        let gone = |p: PathBuf| {
            if p.exists() {
                std::fs::remove_dir_all(&p).map_err(|e| format!("Could not delete {}: {e}", p.display()))
            } else {
                Ok(())
            }
        };
        match what {
            "builtin" => {
                gone(self.sherpa_dir())?;
                gone(self.dir.join("models"))?;
            }
            "python" => {
                for d in ["py", "python", "cache", "hf", "uv"] {
                    gone(self.dir.join(d))?;
                }
                let _ = std::fs::remove_file(self.marker("chatterbox"));
                let _ = std::fs::remove_file(self.marker("whisper"));
            }
            _ => return Err("unknown voice engine".into()),
        }
        Ok(())
    }

    // ------------------------------------------------------------ server

    /// Starts the local Chatterbox / voice-input server (returns at once;
    /// the model loads in the background, see [`Voices::status`]).
    pub async fn start(&mut self, device: &str, stt: bool) -> Result<u16, String> {
        if self.running() {
            return Ok(self.port.unwrap_or_default());
        }
        if !self.python().exists() {
            return Err("Chatterbox is not installed yet.".into());
        }
        self.kill_strays();
        self.repair().await;
        let script = self.dir.join("fsw_voice_server.py");
        std::fs::write(&script, SERVER_SCRIPT).map_err(|e| e.to_string())?;
        let port = free_port().ok_or("No free port for the voice server.")?;
        let log = std::fs::File::create(self.dir.join("server-log.txt")).map_err(|e| e.to_string())?;
        let mut cmd = Command::new(self.python());
        cmd.arg(&script).args(["--port", &port.to_string(), "--device", device]).stdout(std::process::Stdio::null()).stderr(log).kill_on_drop(true);
        if stt {
            cmd.arg("--stt");
        }
        self.env(&mut cmd);
        no_window(&mut cmd);
        let child = cmd.spawn().map_err(|e| format!("Could not start the voice server: {e}"))?;
        self.server = Some(child);
        self.port = Some(port);
        self.device = Some(device.to_string());
        self.stt = stt;
        let http = reqwest::Client::new();
        for _ in 0..120 {
            if !self.running() {
                return Err(format!("The voice server stopped while starting. See {}.", self.dir.join("server-log.txt").display()));
            }
            if health(&http, port).await.is_some() {
                return Ok(port);
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        self.stop().await;
        Err("The voice server took too long to start.".into())
    }

    /// Mends an earlier Chatterbox install that got a setuptools too new for
    /// its watermark library (the model then failed with "'NoneType' object
    /// is not callable"). Runs once; a failure is left for the server to report.
    async fn repair(&self) {
        if !self.marker("chatterbox").exists() || self.marker(REPAIR).exists() {
            return;
        }
        let Some(uv) = self.uv() else { return };
        let log = self.dir.join("install-log.txt");
        let args: Vec<String> = vec!["pip".into(), "install".into(), "--python".into(), path_arg(&self.python()), SETUPTOOLS.into()];
        if self.run_uv(&uv, &args, "Repairing Chatterbox", &|_, _, _| {}, &log).await.is_ok() {
            let _ = std::fs::write(self.marker(REPAIR), SETUPTOOLS);
        }
    }

    pub async fn stop(&mut self) {
        if let Some(mut c) = self.server.take() {
            let _ = c.kill().await;
        }
        self.port = None;
        self.kill_strays();
    }

    /// Ends voice servers left by an earlier run of the game.
    pub fn kill_strays(&self) -> usize {
        let py = self.python();
        if !py.exists() {
            return 0;
        }
        let Ok(mut sys) = sysinfo::System::new() else { return 0 };
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let mine = self.server.as_ref().and_then(|c| c.id());
        let env = std::fs::canonicalize(self.python_env()).unwrap_or_else(|_| self.python_env());
        sys.processes()
            .iter()
            .filter(|(pid, p)| {
                Some(pid.as_u32()) != mine && p.exe().is_some_and(|e| std::fs::canonicalize(e).unwrap_or_else(|_| e.to_path_buf()).starts_with(&env))
            })
            .filter(|(_, p)| p.cmd().iter().any(|a| a.to_string_lossy().contains("fsw_voice_server")))
            .filter(|(_, p)| p.kill())
            .count()
    }

    /// The server's state once it answers.
    pub async fn ready(&mut self, http: &reqwest::Client) -> Result<u16, String> {
        let port = if self.running() { self.port.ok_or("The voice server is not running.")? } else { return Err("The voice server is not running.".into()) };
        match health(http, port).await {
            Some(h) if h["ready"].as_bool() == Some(true) => Ok(port),
            Some(h) if h["stage"].as_str() == Some("failed") => {
                Err(format!("The voice model failed to load: {}", h["error"].as_str().unwrap_or("unknown error")))
            }
            Some(h) => Err(format!("The voice is still {}.", h["stage"].as_str().unwrap_or("loading"))),
            None => Err("The voice server does not answer.".into()),
        }
    }

    // ------------------------------------------------------------ speaking

    /// Reads one sentence with the built-in engine. Returns WAV bytes.
    pub async fn speak_builtin(&self, s: &Speak, threads: u32) -> Result<Vec<u8>, String> {
        let exe = self.tts_exe().ok_or("The built-in voice is not installed.")?;
        let k = self.kokoro_dir();
        let tmp = self.dir.join("tmp");
        tokio::fs::create_dir_all(&tmp).await.map_err(|e| e.to_string())?;
        let out = tmp.join(format!("{:016x}-{}.wav", s.seed ^ fnv(&s.text), std::process::id()));
        let lexicon = k.join(if s.english == "gb" { "lexicon-gb-en.txt" } else { "lexicon-us-en.txt" });
        let mut cmd = Command::new(&exe);
        cmd.arg(format!("--kokoro-model={}", k.join(model_file(&k)).display()))
            .arg(format!("--kokoro-voices={}", k.join("voices.bin").display()))
            .arg(format!("--kokoro-tokens={}", k.join("tokens.txt").display()))
            .arg(format!("--kokoro-data-dir={}", k.join("espeak-ng-data").display()))
            .arg(format!("--kokoro-dict-dir={}", k.join("dict").display()))
            .arg(format!("--kokoro-lexicon={}", lexicon.display()))
            .arg(format!("--num-threads={}", threads.clamp(1, 16)))
            .arg(format!("--sid={}", s.speaker))
            .arg(format!("--speed={:.3}", s.speed.clamp(0.5, 2.0)))
            .arg(format!("--output-filename={}", out.display()))
            .arg(&s.text)
            .current_dir(exe.parent().unwrap_or(Path::new(".")))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        no_window(&mut cmd);
        let child = cmd.spawn().map_err(|e| format!("Could not start the voice engine: {e}"))?;
        let done = tokio::time::timeout(Duration::from_secs(60), child.wait_with_output()).await.map_err(|_| "The voice engine took too long.".to_string())?;
        let done = done.map_err(|e| e.to_string())?;
        let bytes = tokio::fs::read(&out).await;
        let _ = tokio::fs::remove_file(&out).await;
        match bytes {
            Ok(b) if b.len() > 44 => Ok(b),
            _ => {
                let err = String::from_utf8_lossy(&done.stderr);
                let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no sound was made");
                Err(format!("The voice engine failed: {last}"))
            }
        }
    }

    /// Reads one sentence with Chatterbox. `reference` is the person's
    /// reference clip (made by the built-in engine), if any.
    pub async fn speak_chatterbox(&mut self, http: &reqwest::Client, s: &Speak, reference: Option<&Path>, timeout: Duration) -> Result<Vec<u8>, String> {
        let port = self.ready(http).await?;
        let body = serde_json::json!({
            "text": s.text,
            "ref": reference.map(|p| p.to_string_lossy().to_string()),
            "exaggeration": s.emotion,
            "cfg_weight": s.guidance,
            "temperature": 0.8,
            "seed": s.seed % (1 << 31),
        });
        let r = http
            .post(format!("http://127.0.0.1:{port}/tts"))
            .json(&body)
            .timeout(timeout)
            .send()
            .await
            .map_err(|e| format!("The voice server did not answer: {e}"))?;
        if !r.status().is_success() {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            return Err(format!("The voice server failed: {}", v["error"].as_str().unwrap_or("unknown error")));
        }
        Ok(r.bytes().await.map_err(|e| e.to_string())?.to_vec())
    }

    /// Turns a recording into words (voice input).
    pub async fn listen(&mut self, http: &reqwest::Client, wav: &[u8], language: &str) -> Result<String, String> {
        let port = self.ready(http).await?;
        let tmp = self.dir.join("tmp");
        tokio::fs::create_dir_all(&tmp).await.map_err(|e| e.to_string())?;
        let path = tmp.join(format!("heard-{}.wav", std::process::id()));
        tokio::fs::write(&path, wav).await.map_err(|e| e.to_string())?;
        let body = serde_json::json!({"path": path.to_string_lossy(), "language": if language.is_empty() { None } else { Some(language) }});
        let r = http.post(format!("http://127.0.0.1:{port}/stt")).json(&body).timeout(Duration::from_secs(60)).send().await.map_err(|e| e.to_string());
        let _ = tokio::fs::remove_file(&path).await;
        let v: serde_json::Value = r?.json().await.map_err(|e| e.to_string())?;
        match v["text"].as_str() {
            Some(t) => Ok(t.to_string()),
            None => Err(v["error"].as_str().unwrap_or("Voice input failed.").to_string()),
        }
    }

    /// The reference clip for a stock voice, for Chatterbox: the built-in
    /// engine reads a fixed passage once, and the clip is kept.
    pub async fn reference(&self, speaker: u16, english: &str, threads: u32) -> Option<PathBuf> {
        let path = self.dir.join("refs").join(format!("{speaker}-{english}.wav"));
        if path.exists() {
            return Some(path);
        }
        if !self.builtin_installed() {
            return None;
        }
        let s = Speak {
            text: REFERENCE_TEXT.into(),
            speaker,
            english: english.into(),
            speed: 1.0,
            emotion: 0.5,
            guidance: 0.5,
            seed: u64::from(speaker),
            sound: None,
        };
        let wav = self.speak_builtin(&s, threads).await.ok()?;
        let _ = std::fs::create_dir_all(path.parent()?);
        std::fs::write(&path, wav).ok()?;
        Some(path)
    }
}

/// About ten seconds of plain, varied speech for a reference clip.
const REFERENCE_TEXT: &str = "Right, let me tell you how I see it. We worked hard all week on the training ground, and the lads gave everything on Saturday. \
     Some days the ball just will not go in, but you keep going, you stay together, and you come back stronger next time.";

/// Reads one sentence from a speech server with an OpenAI-style address.
pub async fn speak_server(http: &reqwest::Client, cfg: &VoiceConfig, s: &Speak) -> Result<Vec<u8>, String> {
    let voices: Vec<&str> = cfg.server_voices.split(',').map(str::trim).filter(|v| !v.is_empty()).collect();
    let voice = if voices.is_empty() { "default" } else { voices[(s.seed % voices.len() as u64) as usize] };
    let mut text = s.text.clone();
    if cfg.server_tags {
        if let Some(t) = &s.sound {
            text = format!("<{t}> {text}");
        }
    }
    let base = cfg.server_url.trim_end_matches('/');
    let url = if base.ends_with("/v1") { format!("{base}/audio/speech") } else { format!("{base}/v1/audio/speech") };
    let body = serde_json::json!({"model": cfg.server_model, "input": text, "voice": voice, "response_format": "wav", "speed": s.speed});
    let r = http
        .post(&url)
        .json(&body)
        .timeout(Duration::from_secs(cfg.timeout_secs.max(5)))
        .send()
        .await
        .map_err(|e| format!("The speech server did not answer: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("The speech server said {}", r.status()));
    }
    Ok(r.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

async fn health(http: &reqwest::Client, port: u16) -> Option<serde_json::Value> {
    let r = http.get(format!("http://127.0.0.1:{port}/health")).timeout(Duration::from_secs(2)).send().await.ok()?;
    r.json().await.ok()
}

/// The Kokoro model file in the folder (int8 or full).
fn model_file(dir: &Path) -> &'static str {
    if dir.join("model.int8.onnx").exists() {
        "model.int8.onnx"
    } else {
        "model.onnx"
    }
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// A failure worth trying again: the network, not the install itself.
fn network_error(e: &str) -> bool {
    let e = e.to_ascii_lowercase();
    ["timeout", "timed out", "network", "failed to download", "failed to extract", "connection", "i/o operation failed", "reset by peer"]
        .iter()
        .any(|w| e.contains(w))
}

fn path_arg(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

fn append(path: &Path, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(f, "{line}")
}

fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

#[allow(unused_variables)]
fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }
}

#[allow(unused_variables)]
fn executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Some(dir) = path.parent() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let _ = std::fs::set_permissions(e.path(), std::fs::Permissions::from_mode(0o755));
                }
            }
        }
    }
}

/// Unpacks a .tar.bz2 download.
pub(crate) fn unpack_bz2(path: &Path, dest: &Path) -> Result<(), String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    tar::Archive::new(bzip2::read::BzDecoder::new(std::io::BufReader::new(f))).unpack(dest).map_err(|e| format!("Could not unpack the voice download: {e}"))
}

/// Total size of a folder, in bytes.
pub fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => folder_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_load_with_every_area_switch() {
        // Settings saved before the per-area switches existed.
        let old: VoiceConfig = serde_json::from_str(r#"{"engine":"builtin","chats":false,"meetings":true}"#).unwrap();
        assert!(!old.area_on("chats") && old.area_on("meetings") && old.area_on("press") && old.area_on("team_talks"));
        assert!(!old.area_on("kickfeed"), "Kickfeed reading is opt-in");
        assert!(old.own_voice && !old.short_lines && old.match_light);
        let off = VoiceConfig { engine: VoiceEngine::Off, ..old };
        assert!(AREAS.iter().all(|a| !off.area_on(a)), "no voice at all when the engine is off");
        assert!(VoiceConfig::match_day("touchline") && !VoiceConfig::match_day("press"));
    }

    fn hw(vram: Option<f64>, gpu: Option<&str>) -> Hardware {
        Hardware { os: "windows".into(), arch: "x86_64".into(), ram_gb: 64.0, gpu: gpu.map(String::from), vram_gb: vram, unified: false }
    }

    #[test]
    fn catalogue_parses_and_every_platform_has_both_downloads() {
        let c = VoiceCatalogue::built_in();
        for p in ["windows-x86_64", "linux-x86_64", "macos-aarch64"] {
            assert!(c.sherpa.assets.contains_key(p), "{p}");
            assert!(c.uv.assets.contains_key(p), "{p}");
        }
        for e in &c.engines {
            assert!(!e.licence.contains("non-commercial"), "{}", e.name);
        }
        assert!(c.chatterbox.licence == "MIT" && c.kokoro.licence == "Apache-2.0" && c.whisper.licence == "MIT");
        assert!(SERVER_SCRIPT.contains("def main()"));
    }

    #[test]
    fn the_hardware_check_picks_chatterbox_only_with_room_on_the_card() {
        let min = VoiceCatalogue::built_in().chatterbox.min_vram_gb;
        // The development PC: 16 GB card, the 27B model takes about 13.5 GB.
        assert_eq!(recommend(&hw(Some(16.0), Some("NVIDIA GeForce RTX 5060 Ti")), 13.5, min).engine, VoiceEngine::Builtin);
        assert_eq!(recommend(&hw(Some(16.0), Some("NVIDIA GeForce RTX 5060 Ti")), 6.0, min).engine, VoiceEngine::Chatterbox);
        assert_eq!(recommend(&hw(Some(16.0), Some("NVIDIA GeForce RTX 5060 Ti")), 0.0, min).device, "cuda");
        assert_eq!(recommend(&hw(Some(16.0), Some("AMD Radeon RX 7800")), 0.0, min).engine, VoiceEngine::Builtin);
        assert_eq!(recommend(&hw(None, None), 0.0, min).engine, VoiceEngine::Builtin);
        let mac =
            Hardware { os: "macos".into(), arch: "aarch64".into(), ram_gb: 32.0, gpu: Some("Apple silicon GPU".into()), vram_gb: Some(22.0), unified: true };
        assert_eq!(recommend(&mac, 0.0, min).device, "mps");
    }

    #[test]
    fn network_failures_are_tried_again_but_real_failures_are_not() {
        assert!(network_error(
            "Installing Chatterbox failed: error: Failed to download `torch==2.7.1+cu128` | cause: Failed to download distribution due to network timeout."
        ));
        assert!(!network_error("Installing Chatterbox failed: No solution found when resolving dependencies"));
    }

    #[test]
    fn old_settings_files_get_defaults() {
        let c: VoiceConfig = serde_json::from_str(r#"{"engine":"builtin"}"#).unwrap();
        assert_eq!(c.engine, VoiceEngine::Builtin);
        assert!(c.chats && c.barge_in && c.effects && c.crowd);
        assert_eq!(VoiceConfig::default().engine, VoiceEngine::Off);
    }
}
