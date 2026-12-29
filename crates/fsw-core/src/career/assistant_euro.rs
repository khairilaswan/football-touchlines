//! What the assistant knows about the three European competitions.

use super::{has, Action, Intent, Reply};

/// Words for the AI assistant's system prompt.
pub(super) const HOW_TOS: &str = "EUROPE: three European club competitions in the real-world format, only the names differ: \
the Supereuro League (the top one, Tuesdays), the Premieuro League (second, Thursdays) and the Segundoeuro League (third, Thursdays); \
the Supereuro Cup in August is the Supereuro holders against the Premieuro holders. How many clubs a nation sends and where they start \
depends on its rank in the association ranking (five seasons of club results): the top four nations send four clubs straight into \
the Supereuro league phase, smaller nations' champions go through qualifying (a Champions Path and a League Path, four two-legged rounds \
in July and August). The two nations whose clubs did best last season get one extra Supereuro place. Clubs knocked out of qualifying drop \
into the competition below. Each competition has a 36-club league phase from September to January: eight matches against eight different \
clubs, two from each of four pots, four at home and four away, never a club of your own nation. The Segundoeuro League plays six, October \
to December, one against a club from each of six pots. 1st to 8th go straight into the round of \
16, 9th to 24th play two-legged knockout play-offs in February, 25th to 36th are out. From the round of 16 the bracket is fixed by \
league position, every tie is over two legs (extra time and penalties, no away goals) with the better-placed club at home second, and \
the final is one match at a host nation's national stadium in late May. Prize money: a share for reaching the league phase, money for \
each win and draw, for league position and for each round reached. Cups > the competition has the matches, the League phase table and \
pots, and the Association ranking with what each rank earns; Finances shows the European prize money.";

/// Rule replies for these competitions. `t` is the lower-cased text with
/// a space at each end.
pub(super) fn help(t: &str) -> Option<Reply> {
    let euro = has(t, &[" supereuro", " premieuro", " segundoeuro", " europe", " european", " league phase", " coefficient", " association ranking", " qualifying round"]);
    if !euro {
        return None;
    }
    if has(t, &[" coefficient", " ranking", " how many places", " how many clubs", " places", " qualify", " get in", " who goes"]) {
        return Some(
            Reply::new(
                Intent::Open,
                "European places come from the association ranking: five seasons of club results. The top four nations send four clubs \
                 straight into the Supereuro league phase plus their cup winner and fifth-placed club to the Premieuro League; smaller \
                 nations' champions qualify through the Champions Path. Cups > Supereuro League > Association ranking shows every nation \
                 and what its rank earns.",
            )
            .button("Open Cups", Action::Open { screen: "cups".into() }),
        );
    }
    if has(t, &[" league phase", " table", " pot", " pots", " round of 16", " play-off", " playoff", " knockout", " format", " how does", " how do"]) {
        return Some(
            Reply::new(
                Intent::Open,
                "Each European competition has a 36-club league phase: eight matches, two opponents from each of four pots (six in the Segundoeuro League, one from each of six pots). 1st to 8th go \
                 into the round of 16, 9th to 24th play the knockout play-offs, the rest are out. Then two-legged ties and a one-off final. \
                 Cups shows the league phase table and the pots.",
            )
            .button("Open Cups", Action::Open { screen: "cups".into() }),
        );
    }
    None
}
