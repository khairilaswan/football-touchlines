//! The gateway against a mock model server on 127.0.0.1: requests, caching,
//! the budget cap, timeouts, and a full NPC turn played through fsw-core.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fsw_ai::catalogue::ProviderKind;
use fsw_ai::gateway::Route;
use fsw_ai::{AiConfig, AiError, Catalogue, Gateway, Mode, Request};
use serde_json::Value;

/// A tiny HTTP server: answers every POST with `reply(body)` after `delay`.
fn mock(reply: impl Fn(&Value) -> String + Send + Sync + 'static, delay: Duration) -> (u16, Arc<Mutex<Vec<Value>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let mut reader = BufReader::new(s.try_clone().unwrap());
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).ok();
            let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            log.lock().unwrap().push(v.clone());
            std::thread::sleep(delay);
            let out = reply(&v);
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
        }
    });
    (port, seen)
}

fn openai_reply(text: &str) -> String {
    serde_json::json!({"model": "mock", "choices": [{"message": {"role": "assistant", "content": text}}], "usage": {"prompt_tokens": 500, "completion_tokens": 40}}).to_string()
}

fn local_cfg() -> AiConfig {
    AiConfig { mode: Mode::Local, local_model: Some("qwen3-4b".into()), ..AiConfig::default() }
}

fn req(user: &str) -> Request {
    Request { system: "You are a footballer.".into(), history: vec![(false, "You wanted to see me?".into())], user: user.into(), big: false, json_mode: false }
}

/// Raw chunked SSE mock server: sends `chunks` with tiny delays between TCP writes
/// so we can test UTF-8 multi-byte characters split across network packets.
fn mock_sse(chunks: Vec<Vec<u8>>) -> (u16, Arc<Mutex<Vec<Value>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().take(1) {
            let Ok(mut s) = stream else { continue };
            let _ = s.set_nodelay(true);
            let mut reader = BufReader::new(s.try_clone().unwrap());
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).ok();
            let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            log.lock().unwrap().push(v);
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
            let _ = s.flush();
            for chunk in &chunks {
                let _ = s.write_all(chunk);
                let _ = s.flush();
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    });
    (port, seen)
}

#[tokio::test]
async fn local_requests_are_sent_cached_and_metered() {
    let (port, seen) = mock(|_| openai_reply("{\"reply\": \"Fair enough, boss.\", \"tone\": \"calm\", \"intent\": null}"), Duration::ZERO);
    let gw = Gateway::new();
    let cat = Catalogue::built_in();
    let cfg = local_cfg();
    let route = || Gateway::route(&cfg, &cat, false, Some(port), |_| None).unwrap();
    let c = gw.complete(&cfg, &cat, route(), &req("Train harder.")).await.unwrap();
    assert!(c.text.contains("Fair enough"));
    assert!(!c.cached);
    let again = gw.complete(&cfg, &cat, route(), &req("Train harder.")).await.unwrap();
    assert!(again.cached);
    assert_eq!(seen.lock().unwrap().len(), 1, "the cache answered the repeat");
    let body = seen.lock().unwrap()[0].clone();
    let msgs = body["messages"].as_array().unwrap();
    assert_eq!(msgs[0]["role"], "system");
    assert_eq!(msgs.last().unwrap()["content"], "Train harder.");
    assert_eq!(body["chat_template_kwargs"]["enable_thinking"], false);
    let m = gw.meter.lock().unwrap().clone();
    assert_eq!((m.session_in, m.session_out, m.calls, m.cache_hits), (500, 40, 1, 1));
}

#[tokio::test]
async fn off_missing_key_budget_and_timeout_all_fall_back() {
    let cat = Catalogue::built_in();
    let off = AiConfig::default();
    assert!(matches!(Gateway::route(&off, &cat, false, None, |_| None), Err(AiError::Off)));
    let api = AiConfig { mode: Mode::Api, ..AiConfig::default() };
    assert!(matches!(Gateway::route(&api, &cat, false, None, |_| None), Err(AiError::NoKey(_))));
    assert!(matches!(Gateway::route(&local_cfg(), &cat, false, None, |_| None), Err(AiError::NotRunning)));

    // Custom provider with base_url routes cleanly instead of returning "unknown provider custom".
    let custom = AiConfig { mode: Mode::Api, provider: "custom".into(), base_url: Some("http://127.0.0.1:8080/v1".into()), ..AiConfig::default() };
    let cr = Gateway::route(&custom, &cat, false, None, |_| None).unwrap();
    assert_eq!(cr.provider, "custom");
    assert!(cr.local);

    // An online provider over its season cap is not called at all.
    let (port, seen) = mock(|_| openai_reply("hi"), Duration::ZERO);
    let gw = Gateway::new();
    let capped = AiConfig { mode: Mode::Api, provider: "openrouter".into(), season_cap: Some(100), ..AiConfig::default() };
    gw.meter.lock().unwrap().season_in = 150;
    let route = Route {
        kind: ProviderKind::Openai,
        base_url: format!("http://127.0.0.2:{port}/v1"),
        model: "m".into(),
        key: Some("k".into()),
        provider: "openrouter".into(),
        local: false,
    };
    assert_eq!(gw.complete(&capped, &cat, route, &req("hello")).await.unwrap_err(), AiError::Budget);
    assert!(seen.lock().unwrap().is_empty());

    // A slow model times out.
    let (port, _) = mock(|_| openai_reply("too late"), Duration::from_secs(8));
    let slow = AiConfig { mode: Mode::Api, provider: "lmstudio".into(), timeout_secs: 1, ..AiConfig::default() };
    let route = Route {
        kind: ProviderKind::Openai,
        base_url: format!("http://127.0.0.1:{port}/v1"),
        model: "m".into(),
        key: None,
        provider: "lmstudio".into(),
        local: false,
    };
    assert_eq!(gw.complete(&slow, &cat, route, &req("hello")).await.unwrap_err(), AiError::Timeout);
}

#[tokio::test]
async fn anthropic_requests_use_the_messages_api() {
    let (port, seen) = mock(
        |_| {
            serde_json::json!({"model": "claude-haiku-5-5", "stop_reason": "end_turn", "content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": "{\"reply\": \"Noted.\"}"}], "usage": {"input_tokens": 600, "output_tokens": 30}}).to_string()
        },
        Duration::ZERO,
    );
    let gw = Gateway::new();
    let cat = Catalogue::built_in();
    let cfg = AiConfig { mode: Mode::Api, base_url: Some(format!("http://127.0.0.1:{port}/v1")), ..AiConfig::default() };
    let mut route = Gateway::route(&cfg, &cat, false, None, |_| Some("test-key".into())).unwrap();
    // Count this mock as an online provider for the cost meter.
    route.local = false;
    // History ends with a user turn to verify consecutive user messages are merged cleanly.
    let mut r = req("Any news?");
    r.history = vec![(false, "Lead assistant".into()), (true, "First user line".into()), (true, "Second user line".into())];
    let c = gw.complete(&cfg, &cat, route, &r).await.unwrap();
    assert_eq!(c.text, "{\"reply\": \"Noted.\"}");
    let body = seen.lock().unwrap()[0].clone();
    assert_eq!(body["model"], "claude-haiku-5-5");
    assert_eq!(body["system"], "You are a footballer.");
    // Consecutive user turns + final user turn are merged into one user message.
    let msgs = body["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0]["role"], "user");
    assert!(msgs[0]["content"].as_str().unwrap().contains("First user line"));
    assert!(msgs[0]["content"].as_str().unwrap().contains("Any news?"));
    assert!(body.get("temperature").is_none());
    // Default (thinking=false, effort="") does not send unconditional output_config.
    assert!(body.get("output_config").is_none());
    let cost = gw.meter.lock().unwrap().session_cost;
    assert!((cost - (600.0 * 0.10 + 30.0 * 0.50) / 1e6).abs() < 1e-12, "{cost}");
}

#[tokio::test]
async fn sse_stream_preserves_split_utf8_and_meters_usage() {
    let payload = "data: {\"model\":\"gpt-5-mini\",\"choices\":[{\"delta\":{\"content\":\"{\\\"reply\\\": \\\"£50m for José Müller — done!\\\"}\"}}]}\n\ndata: {\"model\":\"gpt-5-mini\",\"choices\":[],\"usage\":{\"prompt_tokens\":1234,\"completion_tokens\":25}}\n\ndata: [DONE]\n\n";
    let raw = payload.as_bytes();
    // Split directly inside the multi-byte UTF-8 sequence of '£' (0xC2 0xA3) and 'é' (0xC3 0xA9).
    let pound = raw.iter().position(|&b| b == 0xC2).unwrap();
    let e_acute = raw.iter().position(|&b| b == 0xC3).unwrap();
    let chunks = vec![raw[..pound + 1].to_vec(), raw[pound + 1..e_acute + 1].to_vec(), raw[e_acute + 1..].to_vec()];
    let (port, seen) = mock_sse(chunks);
    let gw = Gateway::new();
    let cat = Catalogue::built_in();
    let cfg = AiConfig {
        mode: Mode::Api,
        provider: "openai".into(),
        quick_model: "gpt-5-mini".into(),
        base_url: Some(format!("http://127.0.0.1:{port}/v1")),
        ..AiConfig::default()
    };
    let mut route = Gateway::route(&cfg, &cat, false, None, |_| Some("k".into())).unwrap();
    route.local = false;
    let mut streamed = String::new();
    let mut r = req("Deal?");
    r.json_mode = true;
    r.system = "Reply in JSON only.".into();
    let c = gw.complete_streaming(&cfg, &cat, route, &r, |s| streamed = s.to_string()).await.unwrap();
    assert_eq!(c.text, "{\"reply\": \"£50m for José Müller — done!\"}");
    assert!(!c.text.contains('\u{FFFD}'));
    assert_eq!(streamed, c.text);
    assert_eq!(c.input_tokens, 1234);
    assert_eq!(c.output_tokens, 25);
    let body = seen.lock().unwrap()[0].clone();
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert!(body.get("temperature").is_none(), "reasoning model must not receive temperature");
    assert_eq!(body["response_format"]["type"], "json_object");
    let m = gw.meter.lock().unwrap().clone();
    assert_eq!(m.session_in, 1234);
    assert_eq!(m.session_out, 25);
}

#[tokio::test]
async fn anthropic_streaming_parses_deltas_and_usage() {
    let sse = concat!(
        "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"model\":\"claude-haiku-5-5\",\"usage\":{\"input_tokens\":420}}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"{\\\"reply\\\": \\\"José \"}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"is ready.\\\"}\"}}\n\n",
        "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":18}}\n\n",
    );
    let raw = sse.as_bytes();
    let split = raw.iter().position(|&b| b == 0xC3).unwrap();
    let (port, seen) = mock_sse(vec![raw[..split + 1].to_vec(), raw[split + 1..].to_vec()]);
    let gw = Gateway::new();
    let cat = Catalogue::built_in();
    let cfg = AiConfig { mode: Mode::Api, provider: "anthropic".into(), base_url: Some(format!("http://127.0.0.1:{port}/v1")), ..AiConfig::default() };
    let mut route = Gateway::route(&cfg, &cat, false, None, |_| Some("k".into())).unwrap();
    route.local = false;
    let mut saw_chunks = 0usize;
    let c = gw.complete_streaming(&cfg, &cat, route, &req("Ready?"), |_| saw_chunks += 1).await.unwrap();
    assert_eq!(c.text, "{\"reply\": \"José is ready.\"}");
    assert_eq!(saw_chunks, 2);
    assert_eq!(c.input_tokens, 420);
    assert_eq!(c.output_tokens, 18);
    assert_eq!(seen.lock().unwrap()[0]["stream"], true);
}

#[tokio::test]
async fn provider_parameters_and_cache_disabled_behave_cleanly() {
    let (port, seen) = mock(|_| openai_reply("{\"reply\": \"Okay.\"}"), Duration::ZERO);
    let gw = Gateway::new();
    let cat = Catalogue::built_in();

    // 1. Ollama must NOT receive llama.cpp's chat_template_kwargs.
    let mut ollama = AiConfig { mode: Mode::Api, provider: "ollama".into(), quick_model: "qwen3:8b".into(), base_url: Some(format!("http://127.0.0.1:{port}/v1")), ..AiConfig::default() };
    ollama.advanced.cache = false;
    let route = Gateway::route(&ollama, &cat, false, None, |_| None).unwrap();
    gw.complete(&ollama, &cat, route, &req("Hi")).await.unwrap();
    // Re-enabling cache after an uncached call must NOT hit an entry from when cache was off.
    ollama.advanced.cache = true;
    let route = Gateway::route(&ollama, &cat, false, None, |_| None).unwrap();
    let second = gw.complete(&ollama, &cat, route, &req("Hi")).await.unwrap();
    assert!(!second.cached);

    // 2. Gemini 2.5 Pro gets >= 2048 default max_tokens instead of 400.
    let gemini = AiConfig { mode: Mode::Api, provider: "gemini".into(), big_model: "gemini-2.5-pro".into(), base_url: Some(format!("http://127.0.0.1:{port}/v1")), ..AiConfig::default() };
    let mut gr = Gateway::route(&gemini, &cat, true, None, |_| Some("k".into())).unwrap();
    gr.local = false;
    gw.complete(&gemini, &cat, gr, &req("Hi")).await.unwrap();

    let log = seen.lock().unwrap();
    assert!(log[0].get("chat_template_kwargs").is_none(), "ollama must not get chat_template_kwargs");
    assert!(log[0]["max_tokens"].as_u64().unwrap() >= 1024);
    assert!(log[2]["max_tokens"].as_u64().unwrap() >= 2048);
}

/// The phase 3 gate end to end: an NPC turn worded by a model running on
/// this machine, with its intent validated by the game rules.
#[tokio::test]
async fn an_npc_chat_runs_offline_through_a_local_model() {
    use fsw_core::career::{self, Seat, Stop};
    use fsw_core::talk::chat::{self, Kind};
    use fsw_core::{generate, Pack};

    let (port, _) = mock(
        |_| {
            openai_reply("{\"reply\": \"Honestly, gaffer, I just want to play. I'll show you in training.\", \"tone\": \"calm\", \"intent\": {\"kind\": \"mood\", \"value\": 50}}")
        },
        Duration::ZERO,
    );
    let pack = Pack::england();
    let mut world = generate(&pack, 9);
    let club = world.clubs.iter().find(|c| c.tier == 3).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    while c.date < fsw_core::date::Date::new(2026, 9, 1) {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
    }
    let player = world.squad(club).next().unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Player { player }).unwrap();
    let text = "How are you feeling about things?";
    let plan = chat::prepare(&world, &c, id, text, None).unwrap();
    assert!(plan.prompt.tokens <= fsw_core::talk::prompt::MAX_TOKENS());

    let gw = Gateway::new();
    let cat = Catalogue::built_in();
    let cfg = local_cfg();
    let route = Gateway::route(&cfg, &cat, plan.prompt.big, Some(port), |_| None).unwrap();
    let r = Request {
        system: plan.prompt.system.clone(),
        history: plan.prompt.history.clone(),
        user: plan.prompt.user.clone(),
        big: plan.prompt.big,
        json_mode: true,
    };
    let done = gw.complete(&cfg, &cat, route, &r).await.unwrap();
    let reply = chat::parse_reply(&done.text).unwrap();
    let before = c.talk.mood(player);
    let v = chat::apply(&world, &mut c, id, text, None, Some(reply)).unwrap();
    let last = v.conv.turns.last().unwrap();
    assert!(last.by_ai && last.text.contains("I just want to play"));
    // The model asked for +50; the rules allow at most +5 from free talk.
    assert!(i32::from(c.talk.mood(player)) - i32::from(before) <= 5);
}

#[tokio::test]
async fn match_schema_is_scoped_and_part_of_the_cache_key() {
    let (port, seen) = mock(|_| openai_reply(r#"{"reply":"Yes, boss.","reaction":"steady"}"#), Duration::ZERO);
    let gw = Gateway::new();
    let cat = Catalogue::built_in();
    let mut cfg = local_cfg();
    cfg.advanced.cache = true;
    cfg.advanced.thinking = false;
    cfg.advanced.max_reply_tokens = Some(110);
    let route = || Gateway::route(&cfg, &cat, false, Some(port), |_| None).unwrap();
    let question = req("How are your legs?");
    let schema = |reaction: &str| serde_json::json!({"type":"object", "properties":{"reaction":{"enum":[reaction]}}});
    let steady = schema("steady");
    let open = schema("open");
    assert!(!gw.complete_structured(&cfg, &cat, route(), &question, &steady).await.unwrap().cached);
    assert!(gw.complete_structured(&cfg, &cat, route(), &question, &steady).await.unwrap().cached);
    assert!(!gw.complete_structured(&cfg, &cat, route(), &question, &open).await.unwrap().cached);
    assert!(!gw.complete(&cfg, &cat, route(), &question).await.unwrap().cached);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0]["max_tokens"], 110);
    assert_eq!(seen[0]["chat_template_kwargs"]["enable_thinking"], false);
    assert_eq!(seen[0]["response_format"]["json_schema"]["schema"], steady);
    assert_eq!(seen[1]["response_format"]["json_schema"]["schema"], open);
    assert!(seen[2].get("response_format").is_none());
}

#[tokio::test]
async fn ai_suggest_structured_uncached_returns_fresh_batches_on_repeat_clicks() {
    use fsw_core::talk::chat;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let counter = Arc::new(AtomicUsize::new(0));
    let counter_srv = counter.clone();
    let (port, seen) = mock(
        move |_| {
            let n = counter_srv.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                openai_reply(
                    r#"{"suggestions":[{"tone":"calm","text":"We're laying steady foundations for a competitive season."},{"tone":"encouraging","text":"The squad is excited to reward the supporters' faith."},{"tone":"assertive","text":"Our ambition is to fight at the very top of the league."}]}"#,
                )
            } else {
                openai_reply(
                    r#"{"suggestions":[{"tone":"cautious","text":"We won't get ahead of ourselves — every training session matters."},{"tone":"passionate","text":"This club deserves bold, relentless football every single weekend!"},{"tone":"calm","text":"Step by step, we'll build an identity the fans love watching."}]}"#,
                )
            }
        },
        Duration::ZERO,
    );

    let gw = Gateway::new();
    let cat = Catalogue::built_in();
    let mut cfg = local_cfg();
    cfg.advanced.cache = false;
    cfg.advanced.thinking = false;
    let route = || Gateway::route(&cfg, &cat, false, Some(port), |_| None).unwrap();
    let schema = chat::suggestions_schema();
    let prompt_req = Request {
        system: "Suggest 3 replies as JSON object {\"suggestions\": [...]}.".into(),
        history: vec![],
        user: "Reporter: What does that mean for the future of your club?".into(),
        big: false,
        json_mode: true,
    };

    let c1 = gw.complete_structured(&cfg, &cat, route(), &prompt_req, &schema).await.unwrap();
    let c2 = gw.complete_structured(&cfg, &cat, route(), &prompt_req, &schema).await.unwrap();
    assert!(!c1.cached && !c2.cached, "uncached AI Suggest clicks must never replay cached output");
    let s1 = chat::parse_ai_suggestions(&c1.text).unwrap();
    let s2 = chat::parse_ai_suggestions(&c2.text).unwrap();
    assert_eq!(s1.len(), 3);
    assert_eq!(s2.len(), 3);
    assert_ne!(s1[0].text, s2[0].text, "second click must return fresh suggestions");

    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2, "both clicks must reach the local model");
    assert_eq!(seen[0]["response_format"]["type"], "json_schema");
    assert_eq!(seen[0]["response_format"]["json_schema"]["schema"], schema);
}
