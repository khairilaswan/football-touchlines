//! Sending a prompt to the configured provider, with a cache for repeated
//! prompts, a token meter with caps, and a timeout.
//!
//! Requests run side by side up to `AiConfig::parallel` at once: the built-in
//! engine is started with that many slots and serves them as one batch, so
//! ten Kickfeed posts take little longer than one. Two lanes share the
//! slots: conversations (`Lane::Talk`) may use all of them and always wait
//! their turn; background wording (`Lane::Background`: posts, reactions,
//! pre-written lines) leaves one slot free for conversations and, when no
//! slot frees up quickly, gives up with `AiError::Busy` so the caller uses
//! its written template and the game never waits.

use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::catalogue::{Catalogue, ProviderKind};
use crate::config::{Advanced, AiConfig, Mode};

/// Reply/thinking token reserve capped relative to `context` so tight windows
/// (e.g. 2048 tokens with `thinking = true`) never collapse prompt room to 0.
pub fn effective_reserve(context: u32, adv: &Advanced) -> u32 {
    let raw = adv.max_reply_tokens.unwrap_or(if adv.thinking { 2048 } else { 512 });
    if context > 0 {
        let cap = (context / 3).max(256).min(context.saturating_sub(256).max(128));
        raw.min(cap)
    } else {
        raw
    }
}

/// Prompt token room left inside `context` after reserving reply/thinking tokens
/// and a 15% safety margin. Shared by [`prompt_budget`] and pre-flight `fit::fit`.
pub fn prompt_room(context: u32, adv: &Advanced) -> u32 {
    let reserve = effective_reserve(context, adv);
    let room = (context.saturating_sub(reserve) as f64 * 0.85) as u32;
    let floor = 600u32.min(context.saturating_sub(256).max(200));
    room.max(floor)
}

/// Computes the smart-trim prompt token budget for a single conversation turn
/// from the effective AI configuration and the configured upper `ceiling`.
///
/// Leaves a 15% safety margin under the model's context window (after reserving
/// reply/thinking tokens) so `talk::prompt`'s priority trimmer runs cleanly
/// before `fit::squeeze` ever needs to slice the middle of the system prompt.
pub fn prompt_budget(cfg: &AiConfig, ceiling: u32) -> u32 {
    let ceiling = ceiling.max(600);
    let local_ctx = cfg.mode == Mode::Local || (cfg.mode == Mode::Api && matches!(cfg.provider.as_str(), "ollama" | "lmstudio"));
    if local_ctx && cfg.context > 0 {
        prompt_room(cfg.context, &cfg.advanced).min(ceiling).max(600)
    } else {
        ceiling
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Request {
    pub system: String,
    /// Earlier lines, oldest first: (from the player, text).
    pub history: Vec<(bool, String)>,
    pub user: String,
    /// Use the stronger model profile.
    pub big: bool,
    /// Request JSON object decoding when supported by the provider.
    #[serde(default)]
    pub json_mode: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Completion {
    pub text: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub model: String,
    pub cached: bool,
    pub millis: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_per_sec: Option<f32>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum AiError {
    #[error("AI chat is switched off")]
    Off,
    #[error("the AI token budget is used up")]
    Budget,
    #[error("the AI took too long to answer")]
    Timeout,
    #[error("the local AI engine is not running")]
    NotRunning,
    #[error("no API key saved for {0}")]
    NoKey(String),
    #[error("{0}")]
    Http(String),
    #[error("the model declined to answer")]
    Refused,
    #[error("the AI is busy; the written text is used")]
    Busy,
}

/// Which queue a request joins (see the module notes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lane {
    /// Someone is waiting on the answer: a conversation, a press conference.
    #[default]
    Talk,
    /// Words nobody is waiting on yet: posts, reactions, pre-written lines.
    Background,
}

/// How long background wording waits for a free slot before using the
/// template instead.
pub const BUSY_WAIT: Duration = Duration::from_millis(1500);

/// Requests running now, and a bell rung when one finishes.
#[derive(Default)]
struct Slots {
    busy: Mutex<usize>,
    free: tokio::sync::Notify,
}

struct Slot<'a>(&'a Slots);

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        if let Ok(mut b) = self.0.busy.lock() {
            *b = b.saturating_sub(1);
        }
        self.0.free.notify_waiters();
    }
}

impl Slots {
    /// Waits for a slot under `limit`; None when `wait` runs out first.
    async fn take(&self, limit: usize, wait: Option<Duration>) -> Option<Slot<'_>> {
        let deadline = wait.map(|w| tokio::time::Instant::now() + w);
        loop {
            let bell = self.free.notified();
            tokio::pin!(bell);
            bell.as_mut().enable();
            {
                let mut b = self.busy.lock().ok()?;
                if *b < limit {
                    *b += 1;
                    return Some(Slot(self));
                }
            }
            match deadline {
                Some(d) => {
                    if tokio::time::timeout_at(d, bell).await.is_err() {
                        return None;
                    }
                }
                None => bell.await,
            }
        }
    }
}

/// Tokens used this session and this season, and what they cost.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Meter {
    pub session_in: u64,
    pub session_out: u64,
    pub season: i32,
    pub season_in: u64,
    pub season_out: u64,
    pub calls: u64,
    pub cache_hits: u64,
    pub failures: u64,
    /// Dollars, where prices are known.
    pub session_cost: f64,
    pub season_cost: f64,
    pub last_error: Option<String>,
}

impl Meter {
    pub fn session_total(&self) -> u64 {
        self.session_in + self.session_out
    }
    pub fn season_total(&self) -> u64 {
        self.season_in + self.season_out
    }
}

const CACHE_SIZE: usize = 256;

pub struct Gateway {
    http: reqwest::Client,
    cache: Mutex<(HashMap<u64, Completion>, VecDeque<u64>)>,
    pub meter: Mutex<Meter>,
    /// Requests in flight (see the module notes).
    slots: Slots,
}

impl Default for Gateway {
    fn default() -> Self {
        Gateway::new()
    }
}

/// Where a request goes, resolved from the settings.
pub struct Route {
    pub kind: ProviderKind,
    pub base_url: String,
    pub model: String,
    pub key: Option<String>,
    pub provider: String,
    pub local: bool,
}

fn is_local_url(url: &str) -> bool {
    let low = url.to_ascii_lowercase();
    ["://localhost", "://127.", "://[::1]", "://0.0.0.0"].iter().any(|h| low.contains(h))
}

fn is_openai_reasoning(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    let tail = m.rsplit('/').next().unwrap_or(&m);
    tail.starts_with("o1") || tail.starts_with("o3") || tail.starts_with("o4") || tail.starts_with("gpt-5")
}

fn is_gemini_thinking(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    m.contains("gemini-2.5") || m.contains("gemini-3") || m.contains("thinking")
}

fn is_anthropic_adaptive(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    // Claude 4.5 / 4.6 / 5.x support adaptive thinking & output_config.effort.
    m.contains("claude-5") || m.contains("claude-sonnet-5") || m.contains("claude-haiku-5") || m.contains("claude-opus-5") || m.contains("4-5") || m.contains("4-6") || m.contains("5-5")
}

fn is_local_thinking_model(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    m.contains("qwen3") || m.contains("deepseek-r1") || m.contains("qwq")
}

impl Gateway {
    pub fn new() -> Gateway {
        Gateway {
            http: reqwest::Client::builder().connect_timeout(Duration::from_secs(5)).build().unwrap_or_default(),
            cache: Mutex::new((HashMap::new(), VecDeque::new())),
            meter: Mutex::new(Meter::default()),
            slots: Slots::default(),
        }
    }

    /// Requests being answered right now.
    pub fn in_flight(&self) -> usize {
        self.slots.busy.lock().map(|b| *b).unwrap_or(0)
    }

    /// Waits (up to `max`) until no request is being answered, so a picture
    /// can take the graphics card without cutting a reply off.
    pub async fn drain(&self, max: Duration) {
        let deadline = tokio::time::Instant::now() + max;
        while self.in_flight() > 0 && tokio::time::Instant::now() < deadline {
            let _ = tokio::time::timeout_at(deadline, self.slots.free.notified()).await;
        }
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Works out the provider, model and key for a request.
    pub fn route(cfg: &AiConfig, cat: &Catalogue, big: bool, local_port: Option<u16>, key: impl Fn(&str) -> Option<String>) -> Result<Route, AiError> {
        match cfg.mode {
            Mode::Off => Err(AiError::Off),
            Mode::Local => {
                let port = local_port.ok_or(AiError::NotRunning)?;
                Ok(Route {
                    kind: ProviderKind::Openai,
                    base_url: format!("http://127.0.0.1:{port}/v1"),
                    model: cfg.local_model.clone().unwrap_or_default(),
                    key: None,
                    provider: "local".into(),
                    local: true,
                })
            }
            Mode::Api => {
                if let Some(p) = cat.provider(&cfg.provider) {
                    let k = key(&p.id);
                    if p.needs_key && k.is_none() {
                        return Err(AiError::NoKey(p.name.clone()));
                    }
                    let model = if big { &cfg.big_model } else { &cfg.quick_model };
                    let base_url = cfg.base_url.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| p.base_url.clone());
                    let local = is_local_url(&base_url);
                    Ok(Route { kind: p.kind, base_url, model: model.clone(), key: k, provider: p.id.clone(), local })
                } else if cfg.provider == "custom" {
                    let base_url = cfg
                        .base_url
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(|| AiError::Http("custom provider requires a server address".into()))?;
                    let model = if big { &cfg.big_model } else { &cfg.quick_model };
                    let local = is_local_url(&base_url);
                    Ok(Route {
                        kind: ProviderKind::Openai,
                        base_url,
                        model: model.clone(),
                        key: key("custom"),
                        provider: "custom".into(),
                        local,
                    })
                } else {
                    Err(AiError::Http(format!("unknown provider {}", cfg.provider)))
                }
            }
        }
    }

    pub fn reset_season(&self, year: i32) {
        let mut m = self.meter.lock().unwrap();
        if m.season != year {
            m.season = year;
            m.season_in = 0;
            m.season_out = 0;
            m.season_cost = 0.0;
        }
    }

    fn over_budget(&self, cfg: &AiConfig, route: &Route) -> bool {
        if route.local {
            return false;
        }
        let m = self.meter.lock().unwrap();
        cfg.session_cap.is_some_and(|c| m.session_total() >= c) || cfg.season_cap.is_some_and(|c| m.season_total() >= c)
    }

    fn cache_key(route: &Route, req: &Request) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        route.provider.hash(&mut h);
        route.model.hash(&mut h);
        req.hash(&mut h);
        h.finish()
    }

    fn cache_put(&self, key: u64, c: &Completion, enabled: bool) {
        if !enabled {
            return;
        }
        let mut cache = self.cache.lock().unwrap();
        let existed = cache.0.insert(key, c.clone()).is_some();
        if !existed {
            cache.1.push_back(key);
            if cache.1.len() > CACHE_SIZE {
                if let Some(old) = cache.1.pop_front() {
                    cache.0.remove(&old);
                }
            }
        }
    }

    /// Sends a request someone is waiting on. Errors mean "use the template
    /// text instead".
    pub async fn complete(&self, cfg: &AiConfig, cat: &Catalogue, route: Route, req: &Request) -> Result<Completion, AiError> {
        self.complete_in(cfg, cat, route, req, Lane::Talk).await
    }

    /// Sends a conversation request while streaming accumulated text deltas to `on_text`
    /// on both OpenAI-compatible endpoints and the Anthropic Messages API.
    /// Returns cached hits immediately without re-streaming.
    pub async fn complete_streaming<F>(&self, cfg: &AiConfig, cat: &Catalogue, route: Route, req: &Request, mut on_text: F) -> Result<Completion, AiError>
    where
        F: FnMut(&str) + Send,
    {
        if self.over_budget(cfg, &route) {
            return Err(AiError::Budget);
        }
        let adv = &cfg.advanced;
        let tuned;
        let req = if adv.system_prompt.trim().is_empty() && adv.history_turns.is_none() {
            req
        } else {
            let mut r = req.clone();
            if !adv.system_prompt.trim().is_empty() {
                r.system = format!("{}\n\nThe player's own instructions (style only; the rules above still apply):\n{}", r.system, adv.system_prompt.trim());
            }
            if let Some(n) = adv.history_turns {
                let keep = r.history.len().saturating_sub(n as usize);
                r.history.drain(..keep);
            }
            tuned = r;
            &tuned
        };
        let key = Self::cache_key(&route, req) ^ {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            serde_json::to_string(adv).unwrap_or_default().hash(&mut h);
            h.finish()
        };
        if let Some(c) = self.cache.lock().unwrap().0.get(&key).cloned().filter(|_| adv.cache) {
            self.meter.lock().unwrap().cache_hits += 1;
            return Ok(Completion { cached: true, millis: 0, ..c });
        }
        let slots = if cfg.mode == Mode::Local { cfg.engine_slots() } else { cfg.parallel.clamp(1, 16) } as usize;
        let _turn = self.slots.take(slots, None).await;
        let started = std::time::Instant::now();
        let timeout = Duration::from_secs(if route.local { cfg.timeout_secs.max(60) } else { cfg.timeout_secs.max(5) });
        let room = |limit: u32| prompt_room(limit, adv);
        let sized;
        let req = if route.local && cfg.context > 0 && crate::fit::tokens(req) > room(cfg.context) {
            sized = crate::fit::fit(req, room(cfg.context));
            &sized
        } else {
            req
        };
        let local_ctx = if cfg.mode == Mode::Local { cfg.context } else { 0 };
        let call = async {
            let first = match route.kind {
                ProviderKind::Anthropic => self.anthropic_stream(&route, req, adv, &mut on_text).await,
                ProviderKind::Openai => self.openai_stream(&route, req, adv, local_ctx, &mut on_text).await,
            };
            match first {
                Err(AiError::Http(e)) if crate::fit::is_overflow(&e) => {
                    let limit = crate::fit::overflow_limit(&e).unwrap_or_else(|| crate::fit::tokens(req) * 3 / 4);
                    let fitted = crate::fit::fit(req, room(limit));
                    match route.kind {
                        ProviderKind::Anthropic => self.anthropic_stream(&route, &fitted, adv, &mut on_text).await,
                        ProviderKind::Openai => self.openai_stream(&route, &fitted, adv, local_ctx, &mut on_text).await,
                    }
                }
                r => r,
            }
        };
        let result = match tokio::time::timeout(timeout, call).await {
            Ok(r) => r,
            Err(_) => Err(AiError::Timeout),
        };
        let mut m = self.meter.lock().unwrap();
        match result {
            Ok(mut c) => {
                c.millis = started.elapsed().as_millis() as u64;
                if c.tokens_per_sec.is_none() && c.output_tokens > 0 && c.millis > 0 {
                    c.tokens_per_sec = Some(((c.output_tokens as f64 / (c.millis as f64 / 1000.0)) * 10.0).round() as f32 / 10.0);
                }
                m.calls += 1;
                m.session_in += c.input_tokens;
                m.session_out += c.output_tokens;
                m.season_in += c.input_tokens;
                m.season_out += c.output_tokens;
                if let Some((pi, po)) = cat.price(&route.provider, &route.model) {
                    let cost = (c.input_tokens as f64 * pi + c.output_tokens as f64 * po) / 1e6;
                    m.session_cost += cost;
                    m.season_cost += cost;
                }
                m.last_error = None;
                drop(m);
                self.cache_put(key, &c, adv.cache);
                Ok(c)
            }
            Err(e) => {
                m.failures += 1;
                m.last_error = Some(e.to_string());
                Err(e)
            }
        }
    }

    /// Sends a request in a lane (see the module notes).
    pub async fn complete_in(&self, cfg: &AiConfig, cat: &Catalogue, route: Route, req: &Request, lane: Lane) -> Result<Completion, AiError> {
        self.complete_request(cfg, cat, route, req, lane, None).await
    }

    /// Constrain decoding on the bundled server. API routes (including
    /// user-hosted servers) keep their usual request format.
    pub async fn complete_structured(&self, cfg: &AiConfig, cat: &Catalogue, route: Route, req: &Request, schema: &Value) -> Result<Completion, AiError> {
        let format = (cfg.mode == Mode::Local && route.provider == "local").then_some(schema);
        self.complete_request(cfg, cat, route, req, Lane::Talk, format).await
    }

    async fn complete_request(&self, cfg: &AiConfig, cat: &Catalogue, route: Route, req: &Request, lane: Lane, schema: Option<&Value>) -> Result<Completion, AiError> {
        if self.over_budget(cfg, &route) {
            return Err(AiError::Budget);
        }
        let adv = &cfg.advanced;
        let tuned;
        let req = if adv.system_prompt.trim().is_empty() && adv.history_turns.is_none() {
            req
        } else {
            let mut r = req.clone();
            if !adv.system_prompt.trim().is_empty() {
                r.system = format!("{}\n\nThe player's own instructions (style only; the rules above still apply):\n{}", r.system, adv.system_prompt.trim());
            }
            if let Some(n) = adv.history_turns {
                let keep = r.history.len().saturating_sub(n as usize);
                r.history.drain(..keep);
            }
            tuned = r;
            &tuned
        };
        // Different advanced settings give different answers: keep them apart.
        let key = Self::cache_key(&route, req) ^ {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            serde_json::to_string(adv).unwrap_or_default().hash(&mut h);
            if let Some(schema) = schema {
                schema.to_string().hash(&mut h);
            }
            h.finish()
        };
        if let Some(c) = self.cache.lock().unwrap().0.get(&key).cloned().filter(|_| adv.cache) {
            self.meter.lock().unwrap().cache_hits += 1;
            return Ok(Completion { cached: true, millis: 0, ..c });
        }
        let slots = if cfg.mode == Mode::Local { cfg.engine_slots() } else { cfg.parallel.clamp(1, 16) } as usize;
        let _turn = match lane {
            Lane::Talk => self.slots.take(slots, None).await,
            // One slot stays free for conversations.
            Lane::Background => {
                let wait = if cfg.templates_when_busy { Some(BUSY_WAIT) } else { None };
                self.slots.take(slots.saturating_sub(1).max(1), wait).await.ok_or(AiError::Busy)?.into()
            }
        };
        let started = std::time::Instant::now();
        let timeout = Duration::from_secs(if route.local { cfg.timeout_secs.max(60) } else { cfg.timeout_secs.max(5) });
        let room = |limit: u32| prompt_room(limit, adv);
        // Pre-flight fitting for local servers (built-in, Ollama, LM Studio).
        let sized;
        let req = if route.local && cfg.context > 0 && crate::fit::tokens(req) > room(cfg.context) {
            sized = crate::fit::fit(req, room(cfg.context));
            &sized
        } else {
            req
        };
        let local_ctx = if cfg.mode == Mode::Local { cfg.context } else { 0 };
        let call = async {
            let send = |r: &Request| {
                let r = r.clone();
                let route = &route;
                async move {
                    match route.kind {
                        ProviderKind::Anthropic => self.anthropic(route, &r, adv).await,
                        ProviderKind::Openai => self.openai(route, &r, adv, local_ctx, schema).await,
                    }
                }
            };
            match send(req).await {
                // Another server (or a smaller window than set) refused it as
                // too long: shorten it to the size it named and try once more.
                Err(AiError::Http(e)) if crate::fit::is_overflow(&e) => {
                    let limit = crate::fit::overflow_limit(&e).unwrap_or_else(|| crate::fit::tokens(req) * 3 / 4);
                    send(&crate::fit::fit(req, room(limit))).await
                }
                r => r,
            }
        };
        let result = match tokio::time::timeout(timeout, call).await {
            Ok(r) => r,
            Err(_) => Err(AiError::Timeout),
        };
        let mut m = self.meter.lock().unwrap();
        match result {
            Ok(mut c) => {
                c.millis = started.elapsed().as_millis() as u64;
                if c.tokens_per_sec.is_none() && c.output_tokens > 0 && c.millis > 0 {
                    c.tokens_per_sec = Some(((c.output_tokens as f64 / (c.millis as f64 / 1000.0)) * 10.0).round() as f32 / 10.0);
                }
                m.calls += 1;
                m.session_in += c.input_tokens;
                m.session_out += c.output_tokens;
                m.season_in += c.input_tokens;
                m.season_out += c.output_tokens;
                if let Some((pi, po)) = cat.price(&route.provider, &route.model) {
                    let cost = (c.input_tokens as f64 * pi + c.output_tokens as f64 * po) / 1e6;
                    m.session_cost += cost;
                    m.season_cost += cost;
                }
                m.last_error = None;
                drop(m);
                self.cache_put(key, &c, adv.cache);
                Ok(c)
            }
            Err(e) => {
                m.failures += 1;
                m.last_error = Some(e.to_string());
                Err(e)
            }
        }
    }

    async fn post(&self, url: &str, headers: &[(&str, String)], body: &Value) -> Result<Value, AiError> {
        let mut r = self.http.post(url).json(body);
        for (k, v) in headers {
            r = r.header(*k, v);
        }
        let resp = r.send().await.map_err(|e| if e.is_timeout() { AiError::Timeout } else { AiError::Http(format!("could not reach {url}: {e}")) })?;
        let status = resp.status();
        let v: Value = resp.json().await.map_err(|e| AiError::Http(format!("bad reply: {e}")))?;
        if !status.is_success() {
            let msg = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("request failed");
            return Err(AiError::Http(format!("{status}: {msg}")));
        }
        Ok(v)
    }

    fn openai_body(route: &Route, req: &Request, adv: &Advanced, local_ctx: u32, stream: bool) -> Value {
        let mut messages = vec![json!({"role": "system", "content": req.system})];
        for (user, text) in &req.history {
            messages.push(json!({"role": if *user { "user" } else { "assistant" }, "content": text}));
        }
        messages.push(json!({"role": "user", "content": req.user}));
        let mut body = json!({"model": route.model, "messages": messages, "stream": stream});
        if stream {
            body["stream_options"] = json!({"include_usage": true});
        }
        let openai_reasoning = route.provider == "openai" && is_openai_reasoning(&route.model);
        let gemini_thinking = route.provider == "gemini" && is_gemini_thinking(&route.model);
        if route.provider == "openai" {
            let default_max = if adv.thinking {
                4096
            } else if openai_reasoning {
                2048
            } else {
                1024
            };
            let mut max_out = adv.max_reply_tokens.unwrap_or(default_max);
            if openai_reasoning {
                // Reasoning tokens share max_completion_tokens; avoid starving the visible reply.
                max_out = max_out.max(if adv.thinking { 2048 } else { 512 });
            }
            body["max_completion_tokens"] = json!(max_out);
            if adv.thinking {
                body["reasoning_effort"] = json!(if adv.effort.is_empty() { "medium" } else { adv.effort.as_str() });
            } else if openai_reasoning {
                body["reasoning_effort"] = json!("low");
            }
        } else if gemini_thinking {
            // Gemini 2.5 thinking models share max_tokens with internal thinking tokens.
            let default_max = if adv.thinking { 4096 } else { 2048 };
            let mut max_out = adv.max_reply_tokens.unwrap_or(default_max);
            if route.model.to_ascii_lowercase().contains("pro") {
                max_out = max_out.max(1024);
            }
            body["max_tokens"] = json!(max_out);
            if adv.thinking {
                body["reasoning_effort"] = json!(if adv.effort.is_empty() { "medium" } else { adv.effort.as_str() });
            } else if route.model.to_ascii_lowercase().contains("flash") {
                body["reasoning_effort"] = json!("none");
            }
        } else {
            let default_max = if adv.thinking {
                2048
            } else if route.local && route.provider != "local" && is_local_thinking_model(&route.model) {
                // Ollama/LM Studio ignore llama.cpp's chat_template_kwargs; give thinking models room.
                1024
            } else {
                400
            };
            let mut max_out = adv.max_reply_tokens.unwrap_or(default_max);
            if local_ctx > 0 {
                max_out = max_out.min(effective_reserve(local_ctx, adv));
            }
            body["max_tokens"] = json!(max_out);
        }
        if route.local {
            // Qwen3 and similar: steady sampling with light anti-looping penalties.
            body["temperature"] = json!(0.7);
            body["presence_penalty"] = json!(0.3);
            body["frequency_penalty"] = json!(0.25);
            // `chat_template_kwargs` is a llama.cpp / vLLM extension; Ollama & LM Studio
            // ignore or reject it, so only send it to the bundled llama-server.
            if route.provider == "local" {
                let enable_thinking = adv.thinking && (local_ctx == 0 || local_ctx >= 4096);
                body["chat_template_kwargs"] = json!({"enable_thinking": enable_thinking});
            }
        }
        // OpenAI reasoning models reject temperature and top_p.
        if !openai_reasoning {
            if let Some(t) = adv.temperature {
                body["temperature"] = json!(t.clamp(0.0, 2.0));
            }
            if let Some(p) = adv.top_p {
                body["top_p"] = json!(p.clamp(0.0, 1.0));
            }
        }
        body
    }

    async fn openai(&self, route: &Route, req: &Request, adv: &Advanced, local_ctx: u32, schema: Option<&Value>) -> Result<Completion, AiError> {
        let mut body = Self::openai_body(route, req, adv, local_ctx, false);
        if let Some(schema) = schema {
            body["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "match_reply", "strict": true, "schema": schema}});
        } else if req.json_mode && !adv.thinking && matches!(route.provider.as_str(), "local" | "openai" | "gemini" | "ollama" | "lmstudio") {
            let has_json_word = route.provider != "openai" || req.system.to_ascii_lowercase().contains("json") || req.user.to_ascii_lowercase().contains("json");
            if has_json_word {
                body["response_format"] = json!({"type": "json_object"});
            }
        }
        let mut headers = Vec::new();
        if let Some(k) = &route.key {
            headers.push(("Authorization", format!("Bearer {k}")));
        }
        let url = format!("{}/chat/completions", route.base_url.trim_end_matches('/'));
        let v = self.post(&url, &headers, &body).await?;
        let text = v["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string();
        if text.trim().is_empty() {
            return Err(AiError::Http("empty reply".into()));
        }
        let tps = v["timings"]["predicted_per_second"]
            .as_f64()
            .filter(|&x| x.is_finite() && x > 0.0)
            .map(|x| (x * 10.0).round() as f32 / 10.0);
        Ok(Completion {
            text,
            input_tokens: v["usage"]["prompt_tokens"].as_u64().unwrap_or(0),
            output_tokens: v["usage"]["completion_tokens"].as_u64().unwrap_or(0),
            model: v["model"].as_str().unwrap_or(&route.model).to_string(),
            cached: false,
            millis: 0,
            tokens_per_sec: tps,
        })
    }

    async fn openai_stream<F: FnMut(&str)>(&self, route: &Route, req: &Request, adv: &Advanced, local_ctx: u32, on_text: &mut F) -> Result<Completion, AiError> {
        use futures_util::StreamExt;
        let mut body = Self::openai_body(route, req, adv, local_ctx, true);
        // Apply `json_object` decoding only when explicitly requested via `req.json_mode`
        // (and never when thinking is enabled because `<think>` precedes `{`).
        if req.json_mode && !adv.thinking && matches!(route.provider.as_str(), "local" | "openai" | "gemini" | "ollama" | "lmstudio") {
            let has_json_word = route.provider != "openai" || req.system.to_ascii_lowercase().contains("json") || req.user.to_ascii_lowercase().contains("json");
            if has_json_word {
                body["response_format"] = json!({"type": "json_object"});
            }
        }
        let url = format!("{}/chat/completions", route.base_url.trim_end_matches('/'));
        let mut r = self.http.post(&url).json(&body);
        if let Some(k) = &route.key {
            r = r.header("Authorization", format!("Bearer {k}"));
        }
        let resp = r.send().await.map_err(|e| if e.is_timeout() { AiError::Timeout } else { AiError::Http(format!("could not reach {url}: {e}")) })?;
        let status = resp.status();
        if !status.is_success() {
            let v: Value = resp.json().await.unwrap_or_default();
            let msg = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("request failed");
            return Err(AiError::Http(format!("{status}: {msg}")));
        }
        let mut text = String::new();
        // Buffer raw bytes until ASCII `\n` (0x0A) so multi-byte UTF-8 characters
        // split across TCP chunks are never corrupted into replacement chars.
        let mut raw_buf: Vec<u8> = Vec::new();
        let mut input_tokens = 0u64;
        let mut output_tokens = 0u64;
        let mut model = route.model.clone();
        let mut tps: Option<f32> = None;
        let mut handle_line = |raw_line: &[u8]| {
            let line = String::from_utf8_lossy(raw_line);
            let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else { return };
            if data.is_empty() || data == "[DONE]" {
                return;
            }
            let Ok(v) = serde_json::from_str::<Value>(data) else { return };
            if let Some(m) = v["model"].as_str() {
                model = m.to_string();
            }
            if let Some(u) = v.get("usage") {
                if let Some(i) = u["prompt_tokens"].as_u64() {
                    input_tokens = i;
                }
                if let Some(o) = u["completion_tokens"].as_u64() {
                    output_tokens = o;
                }
            }
            if let Some(p) = v["timings"]["predicted_per_second"].as_f64().filter(|&x| x.is_finite() && x > 0.0) {
                tps = Some((p * 10.0).round() as f32 / 10.0);
            }
            if let Some(delta) = v["choices"][0]["delta"]["content"].as_str() {
                if !delta.is_empty() {
                    text.push_str(delta);
                    on_text(&text);
                }
            }
        };
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| AiError::Http(format!("stream read error: {e}")))?;
            raw_buf.extend_from_slice(&bytes);
            while let Some(nl) = raw_buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = raw_buf.drain(..=nl).collect();
                handle_line(&line[..nl]);
            }
        }
        if !raw_buf.is_empty() {
            handle_line(&raw_buf);
        }
        if text.trim().is_empty() {
            return Err(AiError::Http("empty reply".into()));
        }
        if input_tokens == 0 {
            input_tokens = u64::from(crate::fit::tokens(req));
        }
        if output_tokens == 0 {
            output_tokens = (text.len() as u64 / 4).max(1);
        }
        Ok(Completion { text, input_tokens, output_tokens, model, cached: false, millis: 0, tokens_per_sec: tps })
    }

    fn anthropic_body(route: &Route, req: &Request, adv: &Advanced, stream: bool) -> Value {
        let mut messages: Vec<Value> = Vec::new();
        let push_msg = |msgs: &mut Vec<Value>, role: &str, text: &str| {
            if let Some(last) = msgs.last_mut() {
                if last["role"] == role {
                    let prev = last["content"].as_str().unwrap_or("");
                    last["content"] = json!(format!("{prev}\n\n{text}"));
                    return;
                }
            }
            msgs.push(json!({"role": role, "content": text}));
        };
        for (user, text) in &req.history {
            push_msg(&mut messages, if *user { "user" } else { "assistant" }, text);
        }
        // The conversation must start with the player; drop leading assistant lines.
        while messages.first().is_some_and(|m| m["role"] == "assistant") {
            messages.remove(0);
        }
        push_msg(&mut messages, "user", &req.user);

        let max_tokens = adv.max_reply_tokens.unwrap_or(if adv.thinking { 4096 } else { 2048 }).max(256);
        let mut body = json!({
            "model": route.model,
            "max_tokens": max_tokens,
            "system": req.system,
            "messages": messages,
        });
        if stream {
            body["stream"] = json!(true);
        }
        let adaptive = is_anthropic_adaptive(&route.model);
        if adv.thinking {
            if adaptive {
                body["thinking"] = json!({"type": "adaptive"});
                let effort = if adv.effort.is_empty() { "medium" } else { adv.effort.as_str() };
                body["output_config"] = json!({"effort": effort});
            } else {
                let budget = (max_tokens / 2).clamp(1024, 4096).min(max_tokens.saturating_sub(256).max(1024));
                if max_tokens <= budget {
                    body["max_tokens"] = json!(budget + 512);
                }
                body["thinking"] = json!({"type": "enabled", "budget_tokens": budget});
            }
        } else if !adv.effort.is_empty() && adaptive {
            body["output_config"] = json!({"effort": adv.effort.as_str()});
        }
        body
    }

    /// The Anthropic Messages API over plain HTTP.
    async fn anthropic(&self, route: &Route, req: &Request, adv: &Advanced) -> Result<Completion, AiError> {
        let body = Self::anthropic_body(route, req, adv, false);
        let key = route.key.clone().ok_or_else(|| AiError::NoKey("Anthropic".into()))?;
        let headers = [("x-api-key", key), ("anthropic-version", "2023-06-01".to_string())];
        let url = format!("{}/messages", route.base_url.trim_end_matches('/'));
        let v = self.post(&url, &headers, &body).await?;
        if v["stop_reason"] == "refusal" {
            return Err(AiError::Refused);
        }
        let text: String = v["content"]
            .as_array()
            .map(|blocks| blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join(""))
            .unwrap_or_default();
        if text.trim().is_empty() {
            return Err(AiError::Http("empty reply".into()));
        }
        Ok(Completion {
            text,
            input_tokens: v["usage"]["input_tokens"].as_u64().unwrap_or(0),
            output_tokens: v["usage"]["output_tokens"].as_u64().unwrap_or(0),
            model: v["model"].as_str().unwrap_or(&route.model).to_string(),
            cached: false,
            millis: 0,
            tokens_per_sec: None,
        })
    }

    /// Streaming Anthropic Messages API over SSE with UTF-8 byte buffering.
    async fn anthropic_stream<F: FnMut(&str)>(&self, route: &Route, req: &Request, adv: &Advanced, on_text: &mut F) -> Result<Completion, AiError> {
        use futures_util::StreamExt;
        let body = Self::anthropic_body(route, req, adv, true);
        let key = route.key.clone().ok_or_else(|| AiError::NoKey("Anthropic".into()))?;
        let url = format!("{}/messages", route.base_url.trim_end_matches('/'));
        let resp = self
            .http
            .post(&url)
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await
            .map_err(|e| if e.is_timeout() { AiError::Timeout } else { AiError::Http(format!("could not reach {url}: {e}")) })?;
        let status = resp.status();
        if !status.is_success() {
            let v: Value = resp.json().await.unwrap_or_default();
            let msg = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("request failed");
            return Err(AiError::Http(format!("{status}: {msg}")));
        }
        let mut text = String::new();
        let mut raw_buf: Vec<u8> = Vec::new();
        let mut input_tokens = 0u64;
        let mut output_tokens = 0u64;
        let mut model = route.model.clone();
        let mut refused = false;
        let mut handle_line = |raw_line: &[u8]| {
            let line = String::from_utf8_lossy(raw_line);
            let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else { return };
            if data.is_empty() {
                return;
            }
            let Ok(v) = serde_json::from_str::<Value>(data) else { return };
            match v["type"].as_str() {
                Some("message_start") => {
                    if let Some(m) = v["message"]["model"].as_str() {
                        model = m.to_string();
                    }
                    if let Some(i) = v["message"]["usage"]["input_tokens"].as_u64() {
                        input_tokens = i;
                    }
                }
                Some("content_block_delta") => {
                    if v["delta"]["type"] == "text_delta" {
                        if let Some(delta) = v["delta"]["text"].as_str() {
                            if !delta.is_empty() {
                                text.push_str(delta);
                                on_text(&text);
                            }
                        }
                    }
                }
                Some("message_delta") => {
                    if v["delta"]["stop_reason"] == "refusal" {
                        refused = true;
                    }
                    if let Some(o) = v["usage"]["output_tokens"].as_u64() {
                        output_tokens = o;
                    }
                }
                _ => {}
            }
        };
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| AiError::Http(format!("stream read error: {e}")))?;
            raw_buf.extend_from_slice(&bytes);
            while let Some(nl) = raw_buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = raw_buf.drain(..=nl).collect();
                handle_line(&line[..nl]);
            }
        }
        if !raw_buf.is_empty() {
            handle_line(&raw_buf);
        }
        if refused {
            return Err(AiError::Refused);
        }
        if text.trim().is_empty() {
            return Err(AiError::Http("empty reply".into()));
        }
        if input_tokens == 0 {
            input_tokens = u64::from(crate::fit::tokens(req));
        }
        if output_tokens == 0 {
            output_tokens = (text.len() as u64 / 4).max(1);
        }
        Ok(Completion { text, input_tokens, output_tokens, model, cached: false, millis: 0, tokens_per_sec: None })
    }
}

/// A model server found running on this PC.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Found {
    /// Catalogue provider id ("ollama", "lmstudio").
    pub provider: String,
    pub base_url: String,
    pub models: Vec<String>,
}

/// Looks for Ollama and LM Studio on their usual ports.
pub async fn detect_local(http: &reqwest::Client, cat: &Catalogue) -> Vec<Found> {
    let mut out = Vec::new();
    for p in cat.providers.iter().filter(|p| !p.needs_key) {
        let url = format!("{}/models", p.base_url.trim_end_matches('/'));
        let Ok(Ok(resp)) = tokio::time::timeout(Duration::from_millis(1500), http.get(&url).send()).await else { continue };
        if !resp.status().is_success() {
            continue;
        }
        let v: Value = resp.json().await.unwrap_or(Value::Null);
        let models = v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect()).unwrap_or_default();
        out.push(Found { provider: p.id.clone(), base_url: p.base_url.clone(), models });
    }
    out
}

/// Incrementally extracts the spoken `"reply"` field from a streaming JSON
/// response so the UI can render live dialogue while hiding JSON keys and the
/// trailing `"changes"` verdict object (C1.14). The model's thinking is
/// skipped: nothing shows while a `<think>` block is open, and the field is
/// looked for only after the last one closes (a draft reply inside it never
/// shows). `\uXXXX` escapes, surrogate pairs included, are decoded; an
/// escape cut off at the end of the chunk waits for the next one.
pub fn extract_reply_prefix(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let last = |tags: &[&str]| tags.iter().filter_map(|t| lower.rfind(t).map(|i| (i, i + t.len()))).max();
    let open = last(&["<think>", "<thinking>"]);
    let close = last(&["</think>", "</thinking>"]);
    let from = match (open, close) {
        (Some((o, _)), Some((c, _))) if o > c => return None,
        (Some(_), None) => return None,
        (_, Some((_, end))) => end,
        (None, None) => 0,
    };
    let raw = &raw[from..];
    let key_idx = raw.find("\"reply\"")?;
    let after_key = &raw[key_idx + "\"reply\"".len()..];
    let colon = after_key.find(':')?;
    let after_colon = after_key[colon + 1..].trim_start();
    let body = after_colon.strip_prefix('"')?;
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars();
    // Four hex digits after `\u`, or None when the chunk ends first.
    fn hex4(chars: &mut std::str::Chars<'_>) -> Option<u32> {
        let h: String = chars.by_ref().take(4).collect();
        (h.len() == 4).then(|| u32::from_str_radix(&h, 16).ok()).flatten()
    }
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => {}
                Some('t') => out.push('\t'),
                Some('b') | Some('f') => {}
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some('u') => {
                    let Some(hi) = hex4(&mut chars) else { break };
                    let code = if (0xD800..0xDC00).contains(&hi) {
                        // A high surrogate: its low half follows as `\uXXXX`.
                        let rest = chars.as_str();
                        if rest.len() < 6 {
                            break;
                        }
                        if !rest.starts_with("\\u") {
                            out.push(char::REPLACEMENT_CHARACTER);
                            continue;
                        }
                        chars.next();
                        chars.next();
                        let Some(lo) = hex4(&mut chars) else { break };
                        if !(0xDC00..0xE000).contains(&lo) {
                            out.push(char::REPLACEMENT_CHARACTER);
                            continue;
                        }
                        0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                    } else {
                        hi
                    };
                    out.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                Some(other) => out.push(other),
                None => break, // incomplete escape at end of chunk
            },
            other => out.push(other),
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod stream_tests {
    use super::extract_reply_prefix;

    #[test]
    fn extracts_partial_and_complete_reply_hiding_changes() {
        assert_eq!(extract_reply_prefix("{\"rep"), None);
        assert_eq!(extract_reply_prefix("{\"reply\": \"Boss, I'm"), Some("Boss, I'm".into()));
        assert_eq!(
            extract_reply_prefix("{\"reply\": \"Boss, \\\"honestly\\\" I want to start.\", \"changes\": {\"morale\": 2}}"),
            Some("Boss, \"honestly\" I want to start.".into())
        );
    }

    #[test]
    fn decodes_unicode_escapes_and_waits_for_cut_ones() {
        let bs = '\\';
        let s = format!("{{\"reply\": \"I{bs}u2019m ready, Jos{bs}u00e9{bs}u2014let{bs}u2019s win {bs}ud83d{bs}ude00\"");
        assert_eq!(extract_reply_prefix(&s), Some("I\u{2019}m ready, Jos\u{e9}\u{2014}let\u{2019}s win \u{1F600}".into()));
        // Cut mid-escape: the text before it shows, the escape waits.
        assert_eq!(extract_reply_prefix(&format!("{{\"reply\": \"Jos{bs}u00")), Some("Jos".into()));
        assert_eq!(extract_reply_prefix(&format!("{{\"reply\": \"Hi {bs}ud83d")), Some("Hi ".into()));
    }

    #[test]
    fn thinking_never_streams() {
        // A draft reply inside an open think block shows nothing.
        assert_eq!(extract_reply_prefix("<think>Draft: {\"reply\": \"thinking draft"), None);
        // Once it closes, only the real reply after it shows.
        assert_eq!(
            extract_reply_prefix("<think>Draft: {\"reply\": \"thinking draft\"}</think>{\"reply\": \"Real answer"),
            Some("Real answer".into())
        );
        assert_eq!(extract_reply_prefix("<THINK>x</THINK><think>more"), None);
        // A block the prompt opened: everything up to the closing tag is thinking.
        assert_eq!(extract_reply_prefix("draft {\"reply\": \"no\"}</think>{\"reply\": \"Yes"), Some("Yes".into()));
    }

    #[test]
    fn prompt_budget_scales_dynamically_with_local_context() {
        use crate::config::{AiConfig, Mode};
        use crate::gateway::prompt_budget;

        let mut cfg = AiConfig { mode: Mode::Local, context: 2048, ..AiConfig::default() };
        assert_eq!(prompt_budget(&cfg, 6000), 1305);

        cfg.context = 4096;
        assert_eq!(prompt_budget(&cfg, 6000), 3046);

        cfg.context = 8192;
        assert_eq!(prompt_budget(&cfg, 6000), 6000);

        cfg.advanced.thinking = true;
        assert_eq!(prompt_budget(&cfg, 6000), 5222);

        cfg.context = 20480;
        assert_eq!(prompt_budget(&cfg, 6000), 6000);

        // Tight 2K window with thinking enabled must never collapse prompt_room to 0.
        cfg.context = 2048;
        cfg.advanced.thinking = true;
        assert!(crate::gateway::prompt_room(2048, &cfg.advanced) >= 1000);
        assert_eq!(prompt_budget(&cfg, 6000), crate::gateway::prompt_room(2048, &cfg.advanced));

        // Cloud API providers ignore local context; Ollama/LM Studio honor it.
        cfg.mode = Mode::Api;
        cfg.provider = "anthropic".into();
        cfg.context = 2048;
        cfg.advanced.thinking = false;
        assert_eq!(prompt_budget(&cfg, 6000), 6000);
        cfg.provider = "ollama".into();
        assert_eq!(prompt_budget(&cfg, 6000), 1305);
    }
}
