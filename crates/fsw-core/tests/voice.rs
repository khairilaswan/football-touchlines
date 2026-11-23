//! U3 local voice: every person has a fixed fictional voice, the model's tone
//! is clamped to the person, lines split into sentences to stream, chat lines
//! know who said them and where, and the assistant knows the settings.

use fsw_core::career::assistant::{self, Action};
use fsw_core::career::{self, Career, Seat};
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Kind, NpcReply};
use fsw_core::talk::speech::{self, deliver, sentences, speakable};
use fsw_core::talk::Who;
use fsw_core::{generate, Pack};

fn knob(key: &str, v: f64) -> fsw_core::tuning::Values {
    let mut set = fsw_core::tuning::TuningSet::default();
    set.values.insert(key.to_string(), v);
    fsw_core::tuning::Values::of(&set)
}

fn start() -> (World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, 61);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (world, c)
}

#[test]
fn a_person_always_sounds_the_same_and_people_differ() {
    let (world, c) = start();
    let squad: Vec<u32> = world.squad(c.club_id).map(|p| p.id).collect();
    let a = speech::profile(&world, &c, Who::Player(squad[0]));
    assert_eq!(a, speech::profile(&world, &c, Who::Player(squad[0])), "same person, same voice");
    let all: Vec<_> = squad.iter().map(|&p| speech::profile(&world, &c, Who::Player(p))).collect();
    let distinct: std::collections::BTreeSet<(u16, i32)> = all.iter().map(|v| (v.speaker, v.pitch)).collect();
    assert!(distinct.len() * 10 >= all.len() * 7, "most of a squad sounds different: {} of {}", distinct.len(), all.len());
    for v in &all {
        assert!((speech::SPEED_MIN()..=speech::SPEED_MAX()).contains(&v.speed), "{v:?}");
        assert!(v.pitch.abs() <= 300 && (0.0..=1.0).contains(&v.fire), "{v:?}");
        assert!(!v.summary.is_empty());
    }
}

#[test]
fn accents_follow_nationality_and_can_be_switched_off() {
    let (mut world, c) = start();
    let p = world.squad(c.club_id).next().unwrap().id;
    let set = |w: &mut World, n: &str| w.players.iter_mut().find(|x| x.id == p).unwrap().person.nationality = n.into();
    set(&mut world, "ESP");
    let v = speech::profile(&world, &c, Who::Player(p));
    assert_eq!(v.accent, "Spanish");
    set(&mut world, "BRA");
    assert_eq!(speech::profile(&world, &c, Who::Player(p)).accent, "Portuguese");
    set(&mut world, "ENG");
    let v = speech::profile(&world, &c, Who::Player(p));
    assert_eq!((v.accent.as_str(), v.english.as_str()), ("British", "gb"));
    set(&mut world, "ITA");
    fsw_core::tuning::with_values(&knob("voice.accents", 0.0), || {
        let v = speech::profile(&world, &c, Who::Player(p));
        assert!(v.accent == "British" || v.accent == "American", "{v:?}");
    });
}

#[test]
fn a_steady_person_never_shouts_and_a_fiery_one_can() {
    let (world, c) = start();
    let mut v = speech::profile(&world, &c, Who::Player(world.squad(c.club_id).next().unwrap().id));
    v.temperament = 85;
    v.fire = 0.1;
    let calm = deliver(&v, Some("angry"), None);
    assert_eq!(calm.tone, "annoyed", "a calm person's anger is read as annoyance");
    v.temperament = 15;
    v.fire = 0.95;
    let hot = deliver(&v, Some("angry"), Some("fast"));
    assert_eq!(hot.tone, "angry");
    assert!(hot.emotion > calm.emotion + 0.1, "{} vs {}", hot.emotion, calm.emotion);
    assert!(hot.emotion <= speech::EMOTION_MAX() + 1e-6);
    assert!(hot.speed > deliver(&v, Some("angry"), Some("slow")).speed);
    // Unknown words and nothing at all read as calm.
    assert_eq!(deliver(&v, Some("whimsical"), None).tone, "calm");
    assert_eq!(deliver(&v, None, None).tone, "calm");
    assert!(deliver(&v, Some("calm"), None).emotion >= speech::EMOTION_MIN() - 1e-6);
}

#[test]
fn lines_split_into_sentences_for_streaming() {
    let s = sentences("Listen, boss. I spoke to Mr. Jones about it! Are we going up? We'll see…");
    assert_eq!(s, vec!["Listen, boss.", "I spoke to Mr. Jones about it!", "Are we going up?", "We'll see…"]);
    // Stage directions and mention markup are not read out.
    assert_eq!(speakable("*sighs* Fine. Ask @[Adam Smith](player:7) then."), "Fine. Ask Adam Smith then.");
    assert_eq!(speakable("(smiles) Not bad at all."), "Not bad at all.");
    // A very long sentence is split at commas so the first part plays sooner.
    let long = "We pressed well, we kept the ball, we created chances, we defended the box, we managed the game, we stayed calm when they came at us, and in the end we deserved it.";
    let parts = fsw_core::tuning::with_values(&knob("voice.sentence_max", 60.0), || sentences(long));
    assert!(parts.len() >= 3 && parts.iter().all(|p| p.chars().count() <= 70), "{parts:?}");
    assert!(sentences("...").is_empty());
}

#[test]
fn chat_lines_know_who_said_them_how_and_where() {
    let (world, mut c) = start();
    let p = world.squad(c.club_id).next().unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();
    let ai = NpcReply { reply: "I'm not having it. Not again!".into(), tone: Some("angry".into()), pace: Some("fast".into()), ..NpcReply::default() };
    let v = chat::apply_led(&world, &mut c, id, "You were poor on Saturday.", None, Some(ai), true).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let last = conv.turns.len() - 1;
    assert_eq!(conv.turns[last].pace.as_deref(), Some("fast"), "the model's pace is kept on the line");
    let line = speech::turn_line(&world, &c, &conv, last).expect("their reply is read");
    assert_eq!(line.voice.key, Who::Player(p).key());
    assert_eq!(line.sentences.len(), 2);
    assert_eq!(line.text, v.conv.turns[last].text);
    assert!(["office", "phone", "training_ground", "stadium", "home"].contains(&line.room.as_str()), "{}", line.room);
    // The player's own words are never read out.
    let mine = conv.turns.iter().rposition(|t| t.user).unwrap();
    assert!(speech::turn_line(&world, &c, &conv, mine).is_none());
}

#[test]
fn the_assistant_knows_the_voice_settings() {
    let (_, world, mut c) = {
        let pack = Pack::england();
        let mut world = generate(&pack, 61);
        let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
        let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
        (pack, world, c)
    };
    let s: Vec<assistant::Screen> = ["home", "squad", "devstudio"].iter().map(|k| assistant::Screen::from(*k)).collect();
    let r = assistant::handle(&world, &mut c, "how do I make people speak with a voice?", &s);
    assert!(r.text.contains("Options > Voice and sound"), "{}", r.text);
    assert!(r.buttons.iter().any(|b| b.action == Action::Options), "{r:?}");
    let r = assistant::handle(&world, &mut c, "can I turn the crowd noise down?", &s);
    assert!(r.text.contains("Crowd sound"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "can I use my microphone instead of typing?", &s);
    assert!(r.text.contains("Speak button"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "why do all the players have the same voice?", &s);
    assert!(r.text.contains("accent"), "{}", r.text);
    // The system prompt for the AI assistant covers it too, when asked about it.
    let (system, _) = assistant::chat_prompt(&world, &c, "how do I turn on the voices?", &s);
    assert!(system.contains("VOICE AND SOUND"), "{system}");
    // A plain hello does not carry every how-to (it overflowed 8K windows).
    let (hello, _) = assistant::chat_prompt(&world, &c, "hello", &s);
    assert!(!hello.contains("VOICE AND SOUND"));
}

#[test]
fn scene_lines_find_their_speaker_and_strangers_get_a_voice() {
    let (world, mut c) = start();
    let p = world.squad(c.club_id).next().unwrap();
    let full = p.person.full_name();
    assert_eq!(speech::who_named(&world, &c, &full), Some(Who::Player(p.id)));
    assert_eq!(speech::who_named(&world, &c, "Fourth official"), None);
    let line = |name: &str, text: &str, short: bool| speech::SayLine { name: Some(name.into()), text: text.into(), short, ..Default::default() };
    let l = speech::say_line(&world, &c, &line(&full, "Yes boss. I'll press higher. Leave it with me.", false), "stadium").unwrap();
    assert_eq!(l.voice.key, Who::Player(p.id).key());
    assert_eq!(l.sentences.len(), 3);
    let short = speech::say_line(&world, &c, &line(&full, "Yes boss. I'll press higher.", true), "stadium").unwrap();
    assert_eq!(short.sentences.len(), 1, "short lines read the first sentence only");
    let anon = speech::say_line(&world, &c, &line("Fourth official", "Back in your area, please.", false), "stadium").unwrap();
    assert_eq!(anon.voice, speech::anon_profile("Fourth official"), "a label always gets the same voice");
    // Narration (nobody speaking) is not read.
    assert!(speech::say_line(&world, &c, &speech::SayLine { text: "The crowd roars.".into(), ..Default::default() }, "stadium").is_none());

    // The player's own voice comes from the profile: a woman's voice for a female manager.
    c.profile.first_name = "Alex".into();
    c.profile.last_name = "Reid".into();
    c.profile.gender = fsw_core::career::profile::Gender::Female;
    let me = speech::profile(&world, &c, Who::User);
    assert_eq!(me.key, "user");
    assert!(me.stock.starts_with("bf_") || me.stock.starts_with("af_"), "{me:?}");
    assert_eq!(speech::who_named(&world, &c, "Alex Reid"), Some(Who::User));
}

#[test]
fn each_assistant_personality_has_its_own_fixed_voice() {
    let a = speech::persona_profile("secretary");
    let b = speech::persona_profile("assistant_manager");
    let d = speech::persona_profile("analyst");
    assert_eq!(a, speech::persona_profile("secretary"));
    assert!(a.speaker != b.speaker && b.speaker != d.speaker && a.speaker != d.speaker);
    let l =
        speech::say_line_alone(&speech::SayLine { persona: Some("analyst".into()), text: "Three wins in a row. Good.".into(), ..Default::default() }, "none")
            .unwrap();
    assert_eq!(l.voice.key, "assistant:analyst");
}
