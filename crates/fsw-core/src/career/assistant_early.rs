//! What the assistant knows about missing meetings in a row, ending talks
//! before people have had their say, and storming out of the press room
//! (added Nov 2026).

use super::{can_open, has, open_action, Intent, Reply, Screen};
use crate::career::{agenda, Career};

/// Words for the AI assistant's system prompt.
pub(super) const HOW_TOS: &str = "MISSED MEETINGS AND LEAVING EARLY: \
team, club and board meetings you don't attend (held for you or missed) are counted in a row for each kind; from the third in a row \
everyone there trusts and respects you a little less each time and whoever chairs it for you gains standing with them, and at four in a row \
it reaches the papers and Kickfeed; attending one resets the count, and the meeting report (inbox, Home > Your day > Meetings) says so. \
Ending a conversation or a meeting before someone has had their say (they asked for the talk, have a request waiting, or are unhappy) \
leaves them feeling unheard: a small knock to trust, respect and mood, and they may ask to see you again the next day; the chat window warns \
first and names them. Walking out mid-talk costs more. Leaving a press conference before the last question counts as storming out: \
a prompt asks first, then every reporter trusts you less, the board's confidence dips, the squad's mood dips a little and it makes the papers. \
All of these numbers are in Dev Studio.";

/// Missing meetings in a row, ending talks early and storming out of the
/// press room: what each costs, and where the player stands now.
pub(super) fn help(career: &Career, t: &str, screens: &[Screen]) -> Option<Reply> {
    let streaks = has(t, &[" meeting", " meetings"])
        && has(
            t,
            &[
                " in a row",
                " keep missing",
                " keep skipping",
                " penalty",
                " penalties",
                " happens if i miss",
                " happens if i skip",
                " what if i miss",
                " what if i skip",
            ],
        );
    let early =
        has(t, &[" end early", " ending early", " end a chat early", " end the meeting early", " leave early", " leaving early", " unheard", " cut them off"]);
    let storm = has(
        t,
        &[" storm out", " storming out", " stormed out", " walk out of the press", " leave the press", " leaving the press", " end the press conference"],
    );
    if !streaks && !early && !storm {
        return None;
    }
    let mut text = String::new();
    if streaks {
        text.push_str(&format!(
            "Meetings you don't attend (held for you or missed) are counted in a row for each kind. From the {} in a row, everyone there trusts and respects you a little less each time, and whoever chairs it for you gains standing with them. At {} in a row it reaches the papers and Kickfeed. Going to one resets the count. ",
            ordinal_word(agenda::STREAK_FROM()),
            agenda::PRESS_FROM()
        ));
        if agenda::active(career) {
            let now: Vec<String> = [agenda::Kind::TeamMeeting, agenda::Kind::ClubMeeting, agenda::Kind::BoardMeeting]
                .iter()
                .map(|k| (k, agenda::absences(career, *k)))
                .filter(|(_, n)| *n > 0)
                .map(|(k, n)| format!("{} {n} in a row", k.title().to_lowercase()))
                .collect();
            if !now.is_empty() {
                text.push_str(&format!("Right now: {}. ", now.join(", ")));
            }
        }
    }
    if early {
        text.push_str(
            "If you end a conversation or a meeting before someone has had their say (they asked for the talk, have a request waiting, or are unhappy), they feel unheard: a small knock to trust and mood, and they may ask to see you again the next day. The game warns you before you end it. Walking out mid-talk costs more. ",
        );
    }
    if storm {
        text.push_str(
            "Leaving a press conference before the last question counts as storming out. You are asked first. If you go, every reporter there trusts you less, the board's confidence dips, the squad read about it and it makes the papers and Kickfeed. ",
        );
    }
    text.push_str("The numbers are in Dev Studio (Talk > Ending talks early, Storming out of the press room; Life > Missed meetings).");
    let mut r = Reply::new(Intent::Agenda, text.trim_end().to_string());
    if can_open(screens, "home") {
        r = r.button("Open Your day", open_action("home"));
    }
    Some(r)
}

fn ordinal_word(n: usize) -> &'static str {
    match n {
        2 => "second",
        3 => "third",
        4 => "fourth",
        5 => "fifth",
        6 => "sixth",
        _ => "next few",
    }
}
