//! What a guest at a press conference says, and what the reporters ask them,
//! when no model words it. The rules in [`super::press_guest`] choose how
//! somebody answers; here are the lines for it.

use super::press::Angle;
use super::press_guest::{Job, Take};

/// What an answer is about, as far as the words go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum About {
    /// The match to come.
    Before,
    Won,
    /// A draw counts as one here: nobody sings about it.
    Lost,
    /// Their own form.
    Own,
    /// Their own injury.
    Hurt,
    /// Whether they stay.
    Staying,
    /// The dressing room, the fans, what the manager is like.
    Room,
    /// The manager's job, or the manager's own words.
    Boss,
    /// Arrivals and departures of others.
    Moves,
    /// Just signed.
    New,
    Else,
}

/// The lines for one way to answer. `{opp}` is the opponent, `{club}` the club.
pub(super) fn answers(job: Job, about: About, take: Take) -> &'static [&'static str] {
    use About::*;
    use Take::*;
    if job != Job::Player {
        return staff(job, about, take);
    }
    match (about, take) {
        (Before, Steady) => &[
            "{opp} are a good side and we respect them. If we do our own jobs we'll have a real chance.",
            "We've prepared well this week. Now it's about doing it when the whistle goes.",
            "It'll be a tough one, they always are. We know what we have to do.",
        ],
        (Before, Bold) => &[
            "We're going there to win. I don't see why we should be scared of {opp}.",
            "If we play like we can, {opp} won't live with us.",
            "I can't wait. These are the games you want, and I think we'll win it.",
        ],
        (Before, Loyal) => &[
            "The manager's given us a clear plan for {opp}. We trust it, all of us.",
            "We'd do anything for each other in there, and {opp} will find that out.",
        ],
        (Before, Joke) => {
            &["If I tell you the plan for {opp} I'll be carrying the water bottles at the weekend.", "I've slept fine. Ask me again when I'm in the tunnel."]
        }
        (Before, Shaky) => &[
            "{opp} are... well, they're very good. I don't know. We'll try to, you know, stay in it.",
            "I haven't really... it's a big game, isn't it? I'm trying not to think about it.",
        ],
        (Before, Blunt) => &[
            "If we start like we've started some games, {opp} will punish us. Everybody in there knows it.",
            "I'll say it: we've talked enough. Some of us have to start running.",
        ],
        (Won, Steady) => &[
            "It's a good win, but it's one win. We'll enjoy tonight and start again.",
            "We stuck together when it got hard. That pleased me more than the score.",
        ],
        (Won, Bold) => &["That's what we can do. And there's more to come from us, believe me.", "Nobody will fancy playing us after that."],
        (Won, Loyal) => {
            &["Credit to the manager. What we worked on all week is what won us the game.", "Everyone who came on helped as well. That's the group we've got."]
        }
        (Won, Joke) => &["I'd like to say it was all planned. Some of it was.", "You should have heard the singing in there. Dreadful. Lovely, but dreadful."],
        (Won, Shaky) => &["Yes, it's... I'm happy. Sorry, I'm not very good at this. We won, so... yes."],
        (Won, Blunt) => &[
            "We got away with it at times. Anyone who watched that knows it.",
            "A win's a win, but some of us switched off, and a better side would have hurt us.",
        ],
        (Lost, Steady) => {
            &["It hurts, and it should. We'll look at it honestly and put it right.", "We weren't at our level. No excuses. We get another chance soon."]
        }
        (Lost, Bold) => &[
            "One result doesn't change what I think of this team. We'll put it right, you watch.",
            "We were the better side for long spells. I'd play them again tomorrow.",
        ],
        (Lost, Loyal) => &[
            "Don't look at the manager, look at us. We're the ones who cross the line.",
            "We win together and we take this together. Nobody's pointing fingers.",
        ],
        (Lost, Joke) => &["I've had better afternoons. So have you, by the look of it."],
        (Lost, Shaky) => &[
            "I don't... I don't really know what happened. I keep seeing it in my head, to be honest.",
            "Sorry. It's hard to talk about right now. I let people down.",
        ],
        (Lost, Blunt) => &[
            "It wasn't good enough, and some of us hid out there. That has to stop.",
            "We were second best everywhere. If that upset somebody in the dressing room, good.",
        ],
        (Own, Steady) => &[
            "I'm just working hard, and the lads are finding me. It's never down to one player.",
            "I don't read much into it, good or bad. I'll be back on the training pitch tomorrow.",
        ],
        (Own, Bold) => &["I feel like I can beat anybody at the moment.", "I know what I can do. There's a lot more to come, trust me."],
        (Own, Loyal) => &["The manager put faith in me when it would have been easy not to. I want to pay that back."],
        (Own, Joke) => &["My mum says I've been brilliant. She's the only one I listen to."],
        (Own, Shaky) => {
            &["I try not to... people say a lot of things. I read too much of it, if I'm honest.", "I don't know. I'm trying. I just want to do well."]
        }
        (Own, Blunt) => &["I've been average. I've had a few good days and you lot got excited."],
        (Hurt, Steady) => &["It's getting better every day. I'll be back when the physios say so and not before."],
        (Hurt, Bold) => &["I'd play tomorrow if they let me. They won't let me near a ball, mind."],
        (Hurt, Loyal) => &["Everyone here has looked after me. I just want to get back and help them."],
        (Hurt, Joke) => &["I've watched every series ever made. Please, somebody let me train."],
        (Hurt, Shaky) => &["Some days it's hard. You start to wonder if it'll ever feel right again."],
        (Hurt, Blunt) => &["It's rubbish, being injured. Anyone who tells you different is lying."],
        (Staying, Steady) => &["I've got a contract here and my head's here. The rest is for other people to sort out."],
        (Staying, Bold) => &["I want to win things, and I think I can do that here."],
        (Staying, Loyal) => {
            &["I love this club. I've never said anything else, and I won't today.", "I'm happy here. Write that, because nobody ever writes that."]
        }
        (Staying, Joke) => &["My agent told me to say nothing, so that's me saying nothing."],
        (Staying, Shaky) => &["I don't... can we talk about the football? Please?"],
        (Staying, Blunt) => &["I'd like somebody at the club to sit down with me. That hasn't happened yet."],
        (Staying, Restless) => &[
            "I can't promise you anything. In football you never know where you'll be next season.",
            "I want to play, and I want to be wanted. I'll leave it there.",
        ],
        (Room, Steady) => {
            &["It's a good group. We're honest with each other, and that helps when it gets hard.", "The mood's fine. We work, we have a laugh, we go again."]
        }
        (Room, Bold) => &["There are some big characters in there. I wouldn't swap our dressing room for anyone's."],
        (Room, Loyal) => {
            &["We'd run through a wall for this manager. I mean that.", "The supporters have been brilliant with us. We owe them, and we know it."]
        }
        (Room, Joke) => &["The music's terrible and somebody keeps stealing my slippers. Apart from that, great."],
        (Room, Shaky) => &["It's... yes, it's fine. I think it's fine. I'd rather not say too much."],
        (Room, Blunt) => &["We're too quiet. When something's wrong somebody has to say it, and not enough people do."],
        (Room, Restless) => &["Some of us haven't had much to smile about. I'm not the only one, either."],
        (Boss, Steady) => &["That's not really for me to answer. We play the games, and we're behind the manager."],
        (Boss, Bold) => &["People who write this club off will look silly in May."],
        (Boss, Loyal) => &[
            "Every one of us is behind the manager. Every single one. You can print that.",
            "If anyone's to blame it's the players. The manager can't kick the ball for us.",
        ],
        (Boss, Joke) => &["I'm not falling for that one. I want to play on Saturday."],
        (Boss, Shaky) => &["I don't think I should... that's a question for the manager, isn't it?"],
        (Boss, Blunt) => &["Results decide everything in football. That goes for managers, and it goes for us."],
        (Boss, Restless) => &["You'd better ask the manager. We don't talk that much."],
        (Moves, Steady) => &["That's for the club. Whoever comes in will be made welcome."],
        (Moves, Bold) => &["Bring in whoever you like, they'll have to take the shirt off somebody good."],
        (Moves, Loyal) => &["I like the group we have. If somebody can help us, great."],
        (Moves, Joke) => &["I've put in a word for my cousin. Nobody's rung back."],
        (Moves, Blunt) => &["We could do with some help. You've all got eyes."],
        (New, Steady) => &[
            "It felt right as soon as I spoke to the people here. Now I want to learn the way the team plays and help.",
            "I'm here to work. I know I have to earn my place like everybody else.",
        ],
        (New, Bold) => &[
            "I've come to {club} to win things. I didn't come here to sit and watch.",
            "I think the supporters will like me. I want the ball, and I want it all the time.",
        ],
        (New, Loyal) => &["The manager told me exactly where I fit in, and after that I didn't want to talk to anyone else."],
        (New, Joke) => &["I've been here one day and I've already been lost twice. Good place, though."],
        (New, Shaky) => &["It's a lot of cameras. I'm... I'm very happy. I hope I can show what I can do."],
        (New, Blunt) => &["I wasn't happy where I was. That's the truth, and I'm glad it's over."],
        (_, Steady) => &[
            "I'd rather show it on the pitch than talk about it. We work hard and we trust each other.",
            "We take it one game at a time. Nobody in there is getting carried away.",
        ],
        (_, Bold) => &["I back this team against anyone. I mean that.", "We're not here to make up the numbers. We want to win things."],
        (_, Loyal) => &["The manager's been straight with every one of us, and we'll give everything back."],
        (_, Joke) => &["If I answer that properly I'll be on the bench on Saturday."],
        (_, Shaky) => &["Er... I don't know. I mean, we just... we keep working, I suppose.", "Sorry, can you say that again? I... yes. We'll try our best."],
        (_, Blunt) => &["It's not complicated. Too many of us go quiet when it gets hard."],
        (_, Restless) => &["Ask me in the summer. I don't know where I'll be, and that's the truth."],
    }
}

fn staff(job: Job, about: About, take: Take) -> &'static [&'static str] {
    use About::*;
    use Take::*;
    match (job, about, take) {
        (Job::Medical, Hurt | Else, Steady | Loyal) => &[
            "We take every player on his own. Nobody goes back out because of a date in the diary.",
            "They're all working hard to get back. I won't put a day on it, because then you'd hold me to it.",
        ],
        (Job::Medical, Hurt | Else, Blunt) => &["We play too many games. The body keeps the bill, and it's the body I look after."],
        (Job::Recruitment, Moves | New, Steady | Loyal) => &[
            "We know what we need and we have a list. You won't get a name out of me.",
            "We look at the person as much as the player. It takes time, and we'd rather be right than quick.",
        ],
        (Job::Recruitment, Moves | New, Bold) => {
            &["There isn't a good player in this league we don't know about. When the right one is free, we'll be first at the door."]
        }
        (Job::Recruitment, Moves | New, Joke) => &["My phone bill is frightening. That's all you're getting."],
        (Job::Youth, _, Steady | Loyal) => &["We've got good kids who listen and work. When the manager needs one, he'll be ready."],
        (Job::Youth, _, Bold) => &["There are one or two in our group you'll all be writing about before long."],
        (_, Before, Steady) => &[
            "We've watched plenty of {opp} this week. The players know what to look for.",
            "{opp} do some things very well. We've worked on that, and on what we want to do to them.",
        ],
        (_, Before, Bold) => &["I've seen them train this week. I wouldn't want to be {opp}."],
        (_, Won, Steady | Loyal) => &["The players took what we worked on and carried it out. That's the best feeling in this job."],
        (_, Lost, Steady | Loyal) => &["We'll look at it again tonight, calmly. There were things we can put right on the training pitch."],
        (_, Lost, Blunt) => &["We told them what would happen, and it happened. That's what annoys me."],
        (_, Boss, Loyal | Steady) => &["I work with the manager every day. I've never doubted it for a minute, and nor do the players."],
        (_, _, Steady) => &[
            "The players have done everything we've asked. We keep working, that's all there is to it.",
            "It's been a good week. They've listened, and they've worked.",
        ],
        (_, _, Bold) => &["This group is better than people think. You'll see."],
        (_, _, Loyal) => &["I've worked with a few managers. I know which one I'd pick."],
        (_, _, Joke) => &["I only put the cones out. You want the person in the middle."],
        (_, _, Shaky) => &["I'm usually on the other side of the door for this. Er... we're doing our best, all of us."],
        (_, _, Blunt) => &["Some of them have to do more. They know who they are, because I've told them."],
        (_, _, Restless) => &["I've got my own ambitions, everybody knows that. But today I'm here."],
    }
}

/// How the one who asked takes it.
pub(super) fn reactions(take: Take) -> &'static [&'static str] {
    match take {
        Take::Steady => &["Thanks, {g}.", "Understood. Thanks, {g}."],
        Take::Bold => &["Strong words, {g}. Thank you.", "We'll hold you to that, {g}."],
        Take::Loyal => &["That's clear enough. Thanks, {g}.", "Loyal words, {g}."],
        Take::Joke => &["Ha. Very good, {g}.", "We'll let you off with that one, {g}."],
        Take::Shaky => &["All right, {g}. Thank you.", "Take your time, {g}. Thanks."],
        Take::Blunt => &["Well. That's honest. Thanks, {g}.", "Thank you, {g}. We can use that."],
        Take::Restless => &["Interesting. Thank you, {g}.", "That will be read with interest, {g}."],
    }
}

/// What goes through the room, if anything.
pub(super) fn room(take: Take) -> &'static [&'static str] {
    match take {
        Take::Steady | Take::Loyal => &["The room nods along.", ""],
        Take::Bold => &["Cameras flash.", "That gets the room's attention."],
        Take::Joke => &["A ripple of laughter round the room.", "Even the press officer smiles."],
        Take::Shaky => &["The room goes quiet.", "The press officer leans over and pushes a glass of water across."],
        Take::Blunt => &["Pens scribble. That's tomorrow's back page.", "Several reporters look up at once."],
        Take::Restless => &["Every phone in the room comes out.", "The press officer looks at the ceiling."],
    }
}

/// A question for a guest: what it is about, and the words. `{g}` is how the
/// reporters call them, `{opp}` the opponent, `{score}` the last score.
pub(super) fn questions(job: Job, about: About) -> &'static [(Angle, &'static str)] {
    match (job, about) {
        (_, About::New) => &[
            (Angle::Human, "{g}, welcome. Why {club}?"),
            (Angle::Transfers, "{g}, what did the manager say that won you over?"),
            (Angle::Fans, "{g}, what can the supporters expect from you?"),
            (Angle::Player, "{g}, there will be a lot of eyes on you now. Does that weigh on you?"),
        ],
        (Job::Player, About::Before) => &[
            (Angle::Fixture, "{g}, what kind of game do you expect against {opp}?"),
            (Angle::Fixture, "{g}, {opp} next. How has the mood been in training this week?"),
        ],
        (Job::Player, About::Won) => &[
            (Angle::Result, "{g}, {score} against {opp}. What did that feel like out there?"),
            (Angle::Result, "{g}, take us into the dressing room after that {score}. What was it like?"),
        ],
        (Job::Player, About::Lost) => &[
            (Angle::Result, "{g}, {score} against {opp}. What was said in the dressing room afterwards?"),
            (Angle::Result, "{g}, you were out there. What went wrong against {opp}?"),
        ],
        (Job::Player, About::Own) => &[
            (Angle::Player, "{g}, how do you feel about your own form?"),
            (Angle::Player, "{g}, are you playing the best football of your life, or is there more to come?"),
        ],
        (Job::Player, About::Hurt) => &[(Angle::Injuries, "{g}, how far off are you now?")],
        (Job::Player, About::Staying) => &[(Angle::Future, "{g}, everybody wants to know: will you still be here next season?")],
        (Job::Player, _) => &[
            (Angle::Human, "{g}, what's the manager like to play for?"),
            (Angle::DressingRoom, "{g}, what's the mood like in the dressing room?"),
            (Angle::Fans, "{g}, what would you say to the supporters?"),
        ],
        (Job::Medical, _) => &[
            (Angle::Injuries, "{g}, you run the treatment room. Who should we expect back soon?"),
            (Angle::Injuries, "{g}, are the players asked to do too much?"),
        ],
        (Job::Recruitment, _) => &[(Angle::Transfers, "{g}, how busy is your phone at the moment?"), (Angle::Transfers, "{g}, what is the club short of?")],
        (Job::Youth, _) => &[
            (Angle::Player, "{g}, which of your young players should we be keeping an eye on?"),
            (Angle::Human, "{g}, does the manager give the kids a fair chance?"),
        ],
        (Job::Coach, About::Before) => &[(Angle::Fixture, "{g}, you've studied {opp}. Where are they dangerous?")],
        (Job::Coach, About::Won | About::Lost) => &[(Angle::Tactics, "{g}, what will you look at first when you go back over {opp}?")],
        (Job::Coach, _) => &[
            (Angle::Human, "{g}, you see the manager every day. What don't we see?"),
            (Angle::DressingRoom, "{g}, how has the group been to work with lately?"),
        ],
    }
}
