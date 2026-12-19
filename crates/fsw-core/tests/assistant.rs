//! The pinned assistant: errands it runs, and decisions it hands back.

use fsw_core::career::assistant::{self, Action, Intent};
use fsw_core::career::{self, agenda, Career, Seat, Stop};
use fsw_core::model::{StaffRole, World};
use fsw_core::talk::chat::Kind;
use fsw_core::talk::Who;
use fsw_core::{generate, Pack};

const ALL: &[&str] = &[
    "home",
    "inbox",
    "news",
    "calendar",
    "squad",
    "tactics",
    "training",
    "fixtures",
    "tables",
    "cups",
    "transfers",
    "recruitment",
    "club",
    "history",
    "people",
    "staff",
    "duties",
    "editor",
];
const OWNER: &[&str] = &["home", "inbox", "news", "calendar", "squad", "fixtures", "tables", "cups", "transfers", "club", "history", "people", "editor"];

fn screens(s: &[&str]) -> Vec<assistant::Screen> {
    s.iter().map(|k| assistant::Screen::from(*k)).collect()
}

fn setup(seat: Seat) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, 77);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, seat).unwrap();
    (pack, world, c)
}

fn staff(world: &World, c: &Career, role: StaffRole) -> Who {
    Who::Staff(world.club_staff(c.club_id).filter(|s| s.role == role).max_by_key(|s| s.reputation).unwrap().id)
}

#[test]
fn opens_screens_and_saves() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    let r = assistant::handle(&world, &mut c, "hi can you open the tactic screen for me", &s);
    assert_eq!(r.intent, Intent::Open);
    assert_eq!(r.run, vec![Action::Open { screen: "tactics".into() }]);

    let r = assistant::handle(&world, &mut c, "Take me to the league table please", &s);
    assert_eq!(r.run, vec![Action::Open { screen: "tables".into() }]);

    let r = assistant::handle(&world, &mut c, "save the game", &s);
    assert_eq!(r.run, vec![Action::Save]);

    // The Responsibilities screen: delegation, promises and the squad plan.
    for ask in ["open responsibilities", "show me my promises", "go to the squad plan", "take me to where I delegate jobs to staff"] {
        let r = assistant::handle(&world, &mut c, ask, &s);
        assert_eq!(r.run, vec![Action::Open { screen: "duties".into() }], "{ask}");
    }
    // International football: national teams, call-ups, the ranking.
    for ask in ["open the international page", "show me the world ranking", "take me to the national teams", "show me the globe cup groups"] {
        let mut s = s.clone();
        s.push(assistant::Screen::from("page:international"));
        s.push(assistant::Screen::from("page:world"));
        let r = assistant::handle(&world, &mut c, ask, &s);
        assert_eq!(r.run, vec![Action::Open { screen: "page:international".into() }], "{ask}");
    }
    let r = assistant::handle(&world, &mut c, "open the staff screen", &s);
    assert_eq!(r.run, vec![Action::Open { screen: "staff".into() }]);

    // An owner has no tactics screen.
    let (_, world, mut c) = setup(Seat::club(true, false));
    let r = assistant::handle(&world, &mut c, "open the tactics screen", &screens(OWNER));
    assert!(r.run.is_empty(), "{:?}", r);
}

#[test]
fn hands_football_decisions_to_the_person_in_charge() {
    // As owner, the manager picks the team.
    let (_, world, mut c) = setup(Seat::club(true, false));
    let s = screens(OWNER);
    let manager = staff(&world, &c, StaffRole::Manager);
    for ask in [
        "pick the team for the next match",
        "what formation should we play?",
        "can you change our tactics to pressing",
        "who should start up front on saturday",
    ] {
        let r = assistant::handle(&world, &mut c, ask, &s);
        assert_eq!(r.intent, Intent::Refused, "{ask}: {r:?}");
        assert_eq!(r.redirect.as_ref().and_then(|x| x.who), Some(manager), "{ask}");
        assert!(r.buttons.iter().any(|b| matches!(b.action, Action::Contact { who, .. } if who == manager)), "{ask}: {r:?}");
    }
    // As manager it is your own call; the assistant manager is the adviser.
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    let r = assistant::handle(&world, &mut c, "pick my starting eleven for me", &s);
    assert_eq!(r.intent, Intent::Refused);
    assert_eq!(r.redirect.as_ref().and_then(|x| x.who), Some(staff(&world, &c, StaffRole::AssistantManager)));
    assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "tactics".into() }));

    // Open the screen, but leave the choice.
    let r = assistant::handle(&world, &mut c, "open tactics and pick the team for me", &s);
    assert_eq!(r.run, vec![Action::Open { screen: "tactics".into() }]);
    assert!(r.redirect.is_some());

    // Scouting goes to the chief scout, whatever the seat.
    let target = world.players.iter().find(|p| p.club_id.is_some() && p.club_id != Some(c.club_id)).unwrap();
    let club = world.club(target.club_id.unwrap()).unwrap();
    let ask = format!("can you scout @{} from @{} for me?", target.person.full_name(), club.name);
    let r = assistant::handle(&world, &mut c, &ask, &s);
    assert_eq!(r.intent, Intent::Refused, "{r:?}");
    assert_eq!(r.redirect.as_ref().and_then(|x| x.who), Some(staff(&world, &c, StaffRole::Scout)));
}

#[test]
fn reaches_people_and_coaches_answer_training_questions() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    let p = world.squad(c.club_id).next().unwrap();
    let r = assistant::handle(&world, &mut c, &format!("can you get {} to come and see me", p.person.full_name()), &s);
    assert_eq!(r.intent, Intent::Contact);
    assert_eq!(r.run, vec![Action::Talk { talk: Kind::Player { player: p.id } }]);

    let r = assistant::handle(&world, &mut c, "call the physio", &s);
    assert_eq!(
        r.run,
        vec![Action::Contact { who: staff(&world, &c, StaffRole::Physio), name: fsw_core::talk::name(&world, &c, staff(&world, &c, StaffRole::Physio)) }]
    );

    let r = assistant::handle(&world, &mut c, &format!("how is @{} doing in training lately?", p.person.full_name()), &s);
    assert_eq!(r.intent, Intent::Refused);
    assert!(matches!(r.redirect.and_then(|x| x.who), Some(Who::Staff(_))));

    let r = assistant::handle(&world, &mut c, &format!("who is {}", p.person.full_name()), &s);
    assert_eq!(r.intent, Intent::Lookup);
    assert!(r.buttons.iter().any(|b| b.action == Action::Player { id: p.id }));
}

#[test]
fn keeps_the_diary_and_sums_up_the_news() {
    let (pack, mut world, mut c) = setup(Seat::club(true, true));
    let s = screens(ALL);
    let before = c.diary.reminders.len();
    let r = assistant::handle(&world, &mut c, "Remind me on Friday to call the physio about Jones", &s);
    assert_eq!(r.intent, Intent::Remind);
    assert!(r.changed, "{r:?}");
    let rem = c.diary.reminders.last().unwrap();
    assert_eq!(c.diary.reminders.len(), before + 1);
    assert_eq!(rem.text, "Call the physio about Jones");
    assert_eq!(rem.date.weekday(), 4);
    assert!(rem.stop);

    // Meetings go into the day planner, in a slot that suits them.
    let r = assistant::handle(&world, &mut c, "please arrange a team meeting tomorrow morning", &s);
    assert!(r.changed, "{r:?}");
    let e = c.agenda.entries.last().unwrap();
    assert_eq!((e.kind, e.date, e.slot), (agenda::Kind::TeamMeeting, c.date.add_days(1), agenda::Slot::Morning));
    // A board meeting needs a week's notice: without a date it takes the first free slot.
    let r = assistant::handle(&world, &mut c, "can you schedule a board meeting", &s);
    assert!(r.changed, "{r:?}");
    let e = c.agenda.entries.last().unwrap();
    assert_eq!(e.kind, agenda::Kind::BoardMeeting);
    assert!(c.date.days_until(e.date) >= 7);
    // Too soon unless it is urgent; the reply offers the next slots and the urgent route.
    let r = assistant::handle(&world, &mut c, "arrange a board meeting tomorrow", &s);
    assert!(!r.changed, "{r:?}");
    assert!(r.buttons.iter().any(|b| b.label == "Call it as urgent"), "{r:?}");
    let r = assistant::handle(&world, &mut c, "arrange an urgent board meeting tomorrow", &s);
    assert!(r.changed, "{r:?}");
    assert!(c.agenda.entries.last().unwrap().urgent);

    let r = assistant::handle(&world, &mut c, "what's on my schedule this week?", &s);
    assert_eq!(r.intent, Intent::Agenda);
    assert!(r.text.to_lowercase().contains("team meeting"), "{}", r.text);

    // Play into the season so there is news.
    let mut matches = 0;
    while matches < 3 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
                matches += 1;
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    let r = assistant::handle(&world, &mut c, "can you summarise the news for me", &s);
    assert_eq!(r.intent, Intent::News);
    assert!(r.text.contains('•'), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "where are we in the league?", &s);
    assert_eq!(r.intent, Intent::Status);
    let r = assistant::handle(&world, &mut c, "summarise my inbox", &s);
    assert_eq!(r.intent, Intent::Inbox);
    let b = assistant::briefing(&world, &c);
    assert!(b.text.starts_with("Good morning"));
}

#[test]
fn helps_with_location_and_travel() {
    let (_, world, mut c) = setup(Seat::club(true, false));
    let s = screens(OWNER);
    let r = assistant::handle(&world, &mut c, "where am I?", &s);
    assert_eq!(r.intent, Intent::Travel);
    assert!(r.text.contains("08:00") && r.text.contains("office"), "{}", r.text);

    let r = assistant::handle(&world, &mut c, "take me to the training ground please", &s);
    assert_eq!(r.intent, Intent::Travel, "{}", r.text);
    assert!(r.changed);
    assert_eq!(agenda::place(&c), agenda::Place::TrainingGround);

    let far = world.clubs.iter().filter(|x| x.nation == world.club(c.club_id).unwrap().nation && x.id != c.club_id).last().unwrap();
    let r = assistant::handle(&world, &mut c, &format!("how far is {}?", far.name), &s);
    assert_eq!(r.intent, Intent::Travel);
    assert!(r.text.contains(&far.name), "{}", r.text);

    // Still a screen when the player asks for one.
    let r = assistant::handle(&world, &mut c, "open the tactics screen", &screens(ALL));
    assert_eq!(r.intent, Intent::Open);
    let r = assistant::handle(&world, &mut c, "any travel plans?", &s);
    assert_eq!(r.intent, Intent::Travel);
}

#[test]
fn chats_without_ai_and_knows_only_what_the_club_knows() {
    let (_, world, mut c) = setup(Seat::club(true, false));
    let s = screens(OWNER);
    // Small talk is not a help request.
    let r = assistant::handle(&world, &mut c, "how are you?", &s);
    assert!(r.text.starts_with("Very well"), "{}", r.text);

    // Our own player: exact numbers.
    let ours = world.squad(c.club_id).next().unwrap();
    assert!(assistant::known_quality(&world, &c, ours.id).contains("our own player"));
    // A young player far away nobody has scouted: no potential, a fogged ability.
    let home = world.club(c.club_id).unwrap().clone();
    let far = world
        .players
        .iter()
        .find(|p| {
            p.club_id.and_then(|id| world.club(id)).is_some_and(|x| x.competition_id != home.competition_id && x.region != home.region)
                && world.age(&p.person) < 24
        })
        .unwrap();
    let q = assistant::known_quality(&world, &c, far.id);
    assert!(q.contains("potential unknown"), "{q}");
    assert!(q.contains("between"), "{q}");
    let lines = assistant::club_knowledge(&world, &c, &format!("what's the potential of {}?", far.person.full_name()));
    let line = lines.iter().find(|l| l.contains(&far.person.full_name())).expect("the player is described");
    assert!(line.contains("potential unknown"), "{line}");
    // The rules' lookup says the same.
    let r = assistant::handle(&world, &mut c, &format!("who is {}", far.person.full_name()), &s);
    assert!(r.text.contains("potential unknown"), "{}", r.text);
}

#[test]
fn with_ai_the_model_talks_and_the_rules_act() {
    let (_, world, mut c) = setup(Seat::club(true, false));
    let s = screens(OWNER);
    let (system, user) = assistant::chat_prompt(&world, &c, "how are you?", &s);
    assert!(system.contains(&world.club(c.club_id).unwrap().name));
    assert!(system.contains("Next match"), "{system}");
    assert_eq!(user, "how are you?");

    // Casual chat: the model's words, nothing run.
    let a = assistant::parse_chat("{\"reply\": \"Very well, thanks. Busy week!\", \"command\": null}").unwrap();
    let r = assistant::apply_chat(&world, &mut c, "how are you?", &s, a);
    assert_eq!(r.intent, Intent::Chat);
    assert_eq!(r.text, "Very well, thanks. Busy week!");
    assert!(r.run.is_empty());

    // A command runs through the rules, in the model's words.
    let a = assistant::parse_chat("{\"reply\": \"Here you go.\", \"command\": \"open fixtures\"}").unwrap();
    let r = assistant::apply_chat(&world, &mut c, "show me what games we have", &s, a);
    assert_eq!(r.run, vec![Action::Open { screen: "fixtures".into() }]);
    assert_eq!(r.text, "Here you go.");

    // A booking reports what the game did, not what the model hoped.
    let before = c.diary.reminders.len();
    let a = assistant::parse_chat("{\"reply\": \"Done!\", \"command\": \"remind me tomorrow to call the physio\"}").unwrap();
    let r = assistant::apply_chat(&world, &mut c, "remind me to call the physio tomorrow pls", &s, a);
    assert!(r.changed);
    assert_eq!(c.diary.reminders.len(), before + 1);
    assert!(r.text.contains("in your diary"), "{}", r.text);

    // The model reads the whole request and decides; the game no longer
    // overrides it by matching keywords. A football decision comes back
    // when the model says "decide".
    let a = assistant::parse_chat("{\"reply\": \"Ha, nice try. That one's yours, boss.\", \"command\": null}").unwrap();
    let r = assistant::apply_chat(&world, &mut c, "pick the team for saturday for me", &s, a);
    assert_eq!(r.intent, Intent::Chat);
    assert_eq!(r.text, "Ha, nice try. That one's yours, boss.");
    let a = assistant::parse_chat("{\"reply\": \"I'll leave that to the boss.\", \"command\": \"decide\"}").unwrap();
    let r = assistant::apply_chat(&world, &mut c, "who's the better striker to start?", &s, a);
    assert_eq!(r.intent, Intent::Refused);
}

/// The assistant knows every screen on the menu, including ones added
/// after it was written: the menu is its page registry.
#[test]
fn knows_every_page_on_the_menu() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let mut keys: Vec<&str> = ALL.to_vec();
    keys.extend([
        "facilities",
        "info",
        "contacts",
        "dynamics",
        "states",
        "profile",
        "board",
        "staff",
        "kickfeed",
        "devstudio",
        "stats",
        "an:dash",
        "an:match",
        "an:player",
        "an:team",
        "an:opposition",
        "an:club",
        "an:fsw",
    ]);
    let pages = career::extra::pages(&world, &c);
    let page_keys: Vec<String> = pages.iter().map(|p| format!("page:{}", p.key)).collect();
    let mut s = screens(&keys);
    s.extend(page_keys.iter().map(|k| assistant::Screen::from(k.as_str())));
    for (ask, key) in [
        ("open the facilities page", "facilities"),
        ("take me to the medical centre", "page:medical"),
        ("can you show me the injuries", "page:medical"),
        ("open the deal room", "page:deals"),
        ("go to club business", "page:clubhouse"),
        ("show me the match centre", "page:matchday"),
        ("open financial rules", "page:fairplay"),
        ("open my contacts", "contacts"),
        ("show the dressing room dynamics", "dynamics"),
        ("open my profile", "profile"),
        ("open the job centre", "page:jobs"),
        ("open the board", "board"),
        ("open player states", "states"),
        ("show me the performance dynamics", "states"),
        ("show me who is buzzing", "states"),
        ("open kickfeed", "kickfeed"),
        ("show me social media", "kickfeed"),
        ("show me what the fans are saying on the socials", "kickfeed"),
        ("show me where everyone is", "page:grapevine"),
        ("open the developer studio", "devstudio"),
        ("take me to the tuning", "devstudio"),
        ("show me the game numbers", "devstudio"),
        ("open the stat finder", "stats"),
        ("show me the insights", "stats"),
        ("have we ever lost when he played? show me the with and without", "stats"),
        ("show me some advanced stats", "stats"),
        ("open analytics", "an:dash"),
        ("show me the shot map", "an:match"),
        ("open the pass network", "an:match"),
        ("show me the player radar", "an:player"),
        ("compare players", "an:player"),
        ("open the xg table", "an:team"),
        ("show me the opposition analysis", "an:opposition"),
        ("open the wage efficiency", "an:club"),
        ("show me talk effectiveness", "an:fsw"),
        ("open the season review", "page:analytics"),
        ("show me the league table", "tables"),
    ] {
        let r = assistant::handle(&world, &mut c, ask, &s);
        assert_eq!(r.run, vec![Action::Open { screen: key.into() }], "{ask}: {r:?}");
    }
    // Every core page opens by its own menu label.
    for p in &pages {
        let r = assistant::handle(&world, &mut c, &format!("open {}", p.label), &s);
        assert_eq!(r.run, vec![Action::Open { screen: format!("page:{}", p.key) }], "{}: {r:?}", p.label);
    }
    // A screen the assistant has never heard of is found by its label.
    let mut s2 = s.clone();
    s2.push(assistant::Screen { key: "page:kitroom".into(), label: "Kit room".into(), tip: "Shirts and boots".into(), group: String::new() });
    let r = assistant::handle(&world, &mut c, "open the kit room", &s2);
    assert_eq!(r.run, vec![Action::Open { screen: "page:kitroom".into() }], "{r:?}");

    // The model is told about every screen and what it is for.
    let (system, _) = assistant::chat_prompt(&world, &c, "where do I see injuries?", &s);
    assert!(system.contains("Medical centre: Injuries"), "{system}");
    assert!(system.contains("- Facilities"), "{system}");

    // The menu says where each screen sits; the model is told, and opening a
    // screen says where to find it next time. "Group > label" still opens it.
    let mut s3 = s.clone();
    for x in s3.iter_mut() {
        if x.key == "page:medical" {
            x.group = "Squad".into();
        }
        if x.key == "page:registration" {
            x.group = "Squad > More".into();
        }
    }
    let (system, _) = assistant::chat_prompt(&world, &c, "where do I see injuries?", &s3);
    assert!(system.contains("- Squad > Medical centre: Injuries"), "{system}");
    assert!(system.contains("Ctrl+K"), "{system}");
    let r = assistant::handle(&world, &mut c, "open the medical centre", &s3);
    assert_eq!(r.run, vec![Action::Open { screen: "page:medical".into() }], "{r:?}");
    assert!(r.text.contains("under Squad"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "open squad > more > registration", &s3);
    assert_eq!(r.run, vec![Action::Open { screen: "page:registration".into() }], "{r:?}");
    assert!(r.text.contains("under Squad > More"), "{}", r.text);
}

/// The assistant knows the image studio: it opens it and explains kits and crests.
#[test]
fn explains_faces_and_mood_rings_in_chats() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let mut s = screens(ALL);
    s.push(assistant::Screen { key: "studio".into(), label: "Image studio".into(), tip: "Create, edit or upload pictures".into(), group: String::new() });
    let r = assistant::handle(&world, &mut c, "what does the green ring round his face in the chat mean?", &s);
    assert!(r.text.contains("mood") && r.text.contains("Amber"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "why do some people in chats only show initials instead of a picture?", &s);
    assert!(r.text.contains("initials") && r.text.contains("Image studio"), "{}", r.text);
    assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "studio".into() }), "{r:?}");
    // Picture questions that are not about chats still go to the studio.
    let r = assistant::handle(&world, &mut c, "how do I change our crest?", &s);
    assert!(r.text.contains("Club identity"), "{}", r.text);
}

#[test]
fn knows_the_image_studio() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let mut s = screens(ALL);
    s.extend(screens(&["info"]));
    s.push(assistant::Screen { key: "studio".into(), label: "Image studio".into(), tip: "Create, edit or upload pictures".into(), group: String::new() });
    let r = assistant::handle(&world, &mut c, "open the image studio", &s);
    assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "studio".into() }) || r.run == vec![Action::Open { screen: "studio".into() }], "{r:?}");
    let r = assistant::handle(&world, &mut c, "how do I change our crest?", &s);
    assert!(r.text.contains("Club identity"), "{}", r.text);
    assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "info".into() }), "{r:?}");
    let r = assistant::handle(&world, &mut c, "how can I put a player in our kit in his picture?", &s);
    assert!(r.text.contains("Club home kit"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "can I upload a photo of my striker?", &s);
    assert!(r.text.contains("Upload"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "can I keep playing while a picture is drawing?", &s);
    assert!(r.text.contains("background"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "the pictures take forever to generate, can I make them faster?", &s);
    assert!(r.text.contains("Draft") && r.text.contains("Fast mode"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "how do I turn on the fast mode for pictures in the studio?", &s);
    assert!(r.text.contains("Fast mode (Lightning)"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "how do I cancel a picture while the studio is drawing it?", &s);
    assert!(r.text.contains("Cancel"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "can I minimise the image studio?", &s);
    assert!(r.text.contains("minimise"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "where are the advanced settings for the image studio, like steps and lora?", &s);
    assert!(r.text.contains("Advanced settings"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "the image studio failed with an error when I made a picture", &s);
    assert!(r.text.contains("engine-log.txt"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "why does the AI use classic replies while the image studio draws a picture?", &s);
    assert!(r.text.contains("Rest the AI while a picture is drawing"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "can the image studio draw profile pictures for the whole team in bulk?", &s);
    assert!(r.text.contains("Browse") && r.buttons.iter().any(|b| b.action == Action::Open { screen: "studio-browse".into() }), "{r:?}");
    let r = assistant::handle(&world, &mut c, "how do I delete an image model I downloaded?", &s);
    assert!(r.text.contains("Delete"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "my photo is too big to upload to the image studio", &s);
    assert!(r.text.contains("1 MB"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "will new pictures of my striker look like his profile picture?", &s);
    assert!(r.text.contains("reference"), "{}", r.text);
    // The model hears about it too.
    let (system, _) = assistant::chat_prompt(&world, &c, "anything", &s);
    assert!(system.contains("Image studio"), "{system}");
}

/// The assistant explains routines and passes on meeting reports.
#[test]
fn knows_routines_and_meeting_reports() {
    let (_, mut world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    let r = assistant::handle(&world, &mut c, "how do I set up my routines?", &s);
    assert!(r.text.contains("Home > Your day > Routine"), "{}", r.text);
    assert!(r.buttons.iter().any(|b| b.label == "Open Your day"), "{r:?}");
    let r = assistant::handle(&world, &mut c, "what happened at the meeting I missed?", &s);
    assert!(r.text.contains("No meeting"), "{}", r.text);
    // Someone holds today's team meeting for the player: the assistant knows.
    agenda::view(&world, &mut c);
    let id = c.agenda.entries.iter().find(|e| e.kind == agenda::Kind::TeamMeeting && e.routine).map(|e| (e.id, e.date)).unwrap();
    c.date = id.1;
    agenda::hand_over(&mut world, &mut c, id.0).unwrap();
    let r = assistant::handle(&world, &mut c, "what happened at the last meeting?", &s);
    assert!(r.text.contains("chaired it"), "{}", r.text);
    // "Open the schedule" goes to Home, where the schedule lives.
    let r = assistant::handle(&world, &mut c, "open the schedule", &s);
    assert_eq!(r.run, vec![Action::Open { screen: "home".into() }], "{r:?}");
}

#[test]
fn explains_meetings_and_press_conferences() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    let r = assistant::handle(&world, &mut c, "my captain keeps interrupting in the meeting, how do I talk to one person?", &s);
    assert!(r.text.contains("click them in the room list"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "how do press conferences work?", &s);
    assert!(r.text.contains("reporters"), "{}", r.text);
    assert!(r.text.contains("headlines"), "{}", r.text);
}

#[test]
fn explains_performance_dynamics_and_offers_the_page() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let mut keys: Vec<&str> = ALL.to_vec();
    keys.push("states");
    let s = screens(&keys);
    let r = assistant::handle(&world, &mut c, "how do player states work?", &s);
    assert_eq!(r.intent, assistant::Intent::Help, "{r:?}");
    assert!(r.text.contains("past 100"), "{}", r.text);
    assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "states".into() }), "{r:?}");
    // The language model is told what the system is.
    let (system, _) = assistant::chat_prompt(&world, &c, "why is he playing so well", &s);
    assert!(system.contains("PERFORMANCE DYNAMICS"));
    assert!(system.contains("Player states"));
}

#[test]
fn explains_kickfeed_and_offers_the_page() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let mut keys: Vec<&str> = ALL.to_vec();
    keys.push("kickfeed");
    let s = screens(&keys);
    let r = assistant::handle(&world, &mut c, "how does kickfeed work?", &s);
    assert_eq!(r.intent, assistant::Intent::Help, "{r:?}");
    assert!(r.text.contains("Ask staff"), "{}", r.text);
    // U2: it knows Kickfeed is AI-led and where the limits are.
    assert!(r.text.contains("AI-led") && r.text.contains("AI-led Kickfeed"), "{}", r.text);
    assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "kickfeed".into() }), "{r:?}");
    let (system, _) = assistant::chat_prompt(&world, &c, "what are the fans saying", &s);
    assert!(system.contains("KICKFEED"));
    assert!(system.contains("Kickfeed is AI-led"));
    // Only the how-tos that match the question go in (all of them overflowed 8K windows).
    let (system, _) = assistant::chat_prompt(&world, &c, "where is everyone right now?", &s);
    assert!(system.contains("WHERE PEOPLE ARE"), "{system}");
}

#[test]
fn explains_the_developer_studio() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(&["devstudio", "home"]);
    let r = assistant::handle(&world, &mut c, "how does the developer studio work?", &s);
    assert!(r.text.contains("Presets"), "{r:?}");
    assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "devstudio".into() }), "{r:?}");
}

#[test]
fn explains_scouting_and_offers_recruitment() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    for q in ["how does scouting work?", "what is a data pack?", "how do I invite a player on trial?"] {
        let r = assistant::handle(&world, &mut c, q, &s);
        assert_eq!(r.intent, assistant::Intent::Help, "{q}: {r:?}");
        assert!(r.text.contains("Recruitment"), "{q}: {}", r.text);
        assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "recruitment".into() }), "{q}: {r:?}");
    }
    let r = assistant::handle(&world, &mut c, "open the shortlist", &s);
    let opens = |r: &assistant::Reply| r.run.iter().chain(r.buttons.iter().map(|b| &b.action)).any(|a| *a == Action::Open { screen: "recruitment".into() });
    assert!(opens(&r), "{r:?}");
}

#[test]
fn answers_analytics_questions_with_a_link_to_the_charts() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(&["an:dash", "an:team", "an:player", "stats"]);
    let r = assistant::handle(&world, &mut c, "are we unlucky this season?", &s);
    assert!(r.run.is_empty(), "{r:?}");
    assert!(r.buttons.iter().any(|b| matches!(&b.action, Action::Open { screen } if screen.starts_with("an:dash|ask|"))), "{r:?}");
    let r = assistant::handle(&world, &mut c, "how does analytics work?", &s);
    assert!(r.text.contains("Dashboard"), "{r:?}");
    // Without the Analytics screens the question falls through to the usual rules.
    let r = assistant::handle(&world, &mut c, "are we unlucky this season?", &screens(&["tables"]));
    assert!(!r.buttons.iter().any(|b| matches!(&b.action, Action::Open { screen } if screen.starts_with("an:"))), "{r:?}");
}

#[test]
fn explains_roles_and_changes_the_tactic_in_plain_words() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    let r = assistant::handle(&world, &mut c, "What does a regista do?", &s);
    assert_eq!(r.intent, Intent::Help);
    assert!(r.text.contains("Regista") && r.text.contains("centre-backs"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "How do partnerships and Plan B work?", &s);
    assert!(r.text.contains("Plan B"), "{}", r.text);
    // A manager can ask for a change in plain words.
    let before = c.clubs[&c.club_id].tactic.instructions.clone();
    let r = assistant::handle(&world, &mut c, "Make us more compact and press higher", &s);
    assert!(r.changed && r.text.starts_with("Done"), "{}", r.text);
    let after = &c.clubs[&c.club_id].tactic.instructions;
    assert_eq!(after.advanced.compactness, (before.advanced.compactness + 1).min(1));
    assert!(after.pressing > before.pressing || before.pressing == 100);
    // "Who is our best striker" stays a lookup, not a role lesson.
    let r = assistant::handle(&world, &mut c, "who is our best striker", &s);
    assert!(!r.text.contains("On the pitch:"), "{}", r.text);
    // An owner cannot change the tactic this way.
    let (_, world, mut o) = setup(Seat::club(true, false));
    let before = o.clubs[&o.club_id].tactic.instructions.clone();
    let r = assistant::handle(&world, &mut o, "Make us more compact", &screens(OWNER));
    assert!(!r.changed);
    assert_eq!(o.clubs[&o.club_id].tactic.instructions, before);
}

#[test]
fn explains_kick_off_times_and_tv_picks() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    for ask in ["what's the kick-off time for our next match?", "why has our match moved for tv?"] {
        let r = assistant::handle(&world, &mut c, ask, &s);
        assert_eq!(r.intent, Intent::Status, "{ask}: {r:?}");
        assert!(r.text.contains("five weeks ahead") && r.text.contains("kick-off"), "{}", r.text);
        assert!(r.buttons.iter().any(|b| b.action == Action::Open { screen: "fixtures".into() }), "{r:?}");
    }
    let (system, _) = assistant::chat_prompt(&world, &c, "when do we play", &s);
    assert!(system.contains("KICK-OFF TIMES"));
}

#[test]
fn explains_animations_and_reduce_motion() {
    let (_, world, mut c) = setup(Seat::club(false, true));
    let s = screens(ALL);
    let r = assistant::handle(&world, &mut c, "how do I turn off the animations?", &s);
    assert_eq!(r.intent, Intent::Help);
    assert!(r.text.contains("Reduce motion"), "{}", r.text);
    assert!(r.text.contains("Options > Look and feel > Animations"), "{}", r.text);
    let r = assistant::handle(&world, &mut c, "what animations are there", &s);
    assert!(r.text.contains("FULL TIME"), "{}", r.text);
}
