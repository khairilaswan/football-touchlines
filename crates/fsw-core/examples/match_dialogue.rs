//! Write synthetic touchline turns as JSONL for benchmarking or offline
//! adapter training. No saves, transcripts or provider requests are read.
use fsw_core::career::{
    self, live,
    sideline::{self, Listener},
    Seat, Stop,
};
use fsw_core::{generate, Pack};
use serde_json::json;
use std::io::{self, Write};

fn prompts(listener: Listener) -> &'static [&'static str] {
    match listener {
        Listener::Player(_) => &[
            "How are your legs?",
            "Keep it simple",
            "Get forward",
            "Hold your position",
            "Press more",
            "Stay on your feet",
            "Take him on",
            "Save your legs",
            "Stay back",
            "Shoot on sight",
            "Clear your orders",
            "Step up",
            "I believe in you",
            "Brilliant work!",
            "That was pathetic",
            "Don't press more",
            "Can you carry on?",
        ],
        Listener::Sub(_) => &["Go warm up", "Are you ready?", "Take a seat", "When you go on, give us width."],
        Listener::Staff(_) => &["How is our shape?", "Who looks tired?", "Any advice on subs?", "What are their strengths?"],
        Listener::Supporters => &["Let's hear you!", "Thank you for backing us!"],
        _ => &["What did you see?", "Please watch those challenges.", "That's a disgrace!"],
    }
}
fn main() -> Result<(), String> {
    let count = std::env::args().nth(1).map_or(Ok(2), |s| s.parse::<u64>()).map_err(|e| e.to_string())?;
    let pack = Pack::england();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for i in 0..count {
        let seed = 2026 + i;
        let mut world = generate(&pack, seed);
        let club = world.clubs.iter().find(|c| c.tier == 2).ok_or("No tier two club")?.id;
        let mut c = career::new_career(&mut world, club, Seat::club(false, true))?;
        c.extra.preseason.auto = false;
        for _ in 0..50 {
            if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
                break;
            }
        }
        let (mut first, _) = live::start(&world, &c)?;
        first.advance(10.);
        for person in sideline::panel(&world, &c, &first).contacts {
            if person.blocked.is_some() {
                continue;
            }
            for &words in prompts(person.listener) {
                // One independent example per fixture state and instruction.
                let (mut session, _) = live::start(&world, &c)?;
                let d = sideline::prepare(&world, &c, &session, person.listener, words)?;
                let schema = d.schema();
                let system = d.system.clone();
                let line = sideline::resolve(&world, &c, &mut session, d, None)?;
                let reply = line.answer.split_whitespace().collect::<Vec<_>>().join(" ");
                if reply.is_empty() || reply.chars().count() > 180 {
                    continue;
                }
                let target = json!({"reply":reply,"reaction":line.reaction});
                let row = json!({"seed":seed,"role":person.listener,"schema":schema,"messages":[
                    {"role":"system","content":system},
                    {"role":"user","content":line.words},
                    {"role":"assistant","content":target.to_string()}
                ]});
                writeln!(out, "{row}").map_err(|e| e.to_string())?;
            }
        }
    }
    out.flush().map_err(|e| e.to_string())
}
