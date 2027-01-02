//! What the assistant knows about the companies page, jadedness, the player
//! search's new filters, the tactics board's named spots, the kit editor
//! and the brand steps in the image studio (added together, Nov 2026).

use super::{has, Action, Intent, Reply};

/// Words for the AI assistant's system prompt.
pub(super) const HOW_TOS: &str = "MORE HOW-TOS: \
World > Companies lists every sponsor company in the game (the same brands in every new career: three giant kit makers, Aurex, Veloria and Kestra, \
then national, regional and local kit makers and sponsors), with stars for size (global, national, regional, local), the clubs each one sponsors \
and its deals with your club; Edit renames a company or changes its industry, size, colours and logo idea, Add company makes a new one, \
Remove takes it out of the game (a running deal with your club ends that day), and Logo opens the Image Studio on its logo. \
Every club has sponsors now, not just yours. \
Jadedness: players who play a lot without a break get tired over months. It is hidden: Squad and Training > Players show a Tiring or Jaded tag, \
the fitness team sends a message, and the player says so in chats. A jaded player tires in matches, recovers slower and gets hurt more; \
a week on Rest (Training > Players, Load) or a few games out freshens him up, and the summer break resets it. \
Transfers > Find players (and Recruitment > Player search): Realistic only shows players who would talk to you, whose asking price fits the transfer \
budget (free agents and players in the last six months of a contract cost nothing) and whose wage demand fits the wage budget; \
Show my players includes your own squad; + Attribute adds as many attribute minimums as you like (all must match); \
the Pitch button opens a pitch with every position (GK, LB, LCB, CB, RCB, RB, LWB, LDM, CDM, RDM, RWB, LM, LCM, CM, RCM, RM, LW, LAM, CAM, RAM, RW, \
SS, LCF, ST, RCF) to click one or more. \
Tactics board: a dragged player snaps to the nearest named spot (the same positions) unless Free placement is ticked; \
spots show their name (LCB, CDM, SS...), and clicking a player's name on the board or above the role cards opens his profile. \
Club info > Kit editor: a player in 3D wears the home, away, third and goalkeeper kits, in studio, day match or night match light; each kit has its colours, \
pattern, collar, sleeves, cuffs, side panels, shorts, socks, number style and the place of the crest and sponsor; it warns when two kits are too alike \
or the number is hard to read; the kits are worn in matches. \
Image Studio, club brand (Club info > Club identity): make the crest first, then the kit supplier's, shirt sponsor's and sleeve sponsor's logos \
(each company's logo lives with the company), then the kits: the game draws each kit itself in the kit editor's design with the real crest \
and logos in place, and an AI that can edit pictures turns that into a photo (without one, the drawing is the picture). \
There is also a training top with the training wear sponsor; stadium pictures match the ground's size and carry the naming-rights sponsor; \
facility pictures follow each facility's level and condition from Club > Facilities and show the crest and the official partner.";

/// Rule replies for these features. `t` is the lower-cased text with a
/// space at each end.
pub(super) fn help(t: &str) -> Option<Reply> {
    // "Only show realistic targets", "filter out unrealistic players".
    let targets = has(t, &[" target", " player", " search", " transfer", " signing", " find "]);
    if targets && has(t, &[" realistic", " unrealistic", " can afford", " affordable", " within budget", " in budget", " would join", " would come"]) {
        return Some(
            Reply::new(
                Intent::Open,
                "I've opened Transfers > Find players with Realistic only on: players who would talk to you, whose clubs' asking prices fit your \
                 transfer budget and whose wage demands fit your wage budget.",
            )
            .run(Action::Open { screen: "find:realistic".into() }),
        );
    }
    if has(t, &[" sponsor", " companies", " company", " brands", " kit maker", " kit supplier", " sportswear"])
        && has(t, &[" where", " see", " list", " all ", " edit", " remove", " delete", " change", " rename", " show", " which"])
    {
        return Some(
            Reply::new(
                Intent::Open,
                "Every sponsor company is in World > Companies: kit makers first, with their size, the clubs they sponsor and your deals. \
                 Edit, Add company and Remove are there too, and Logo draws a company's logo. Your own deals and offers are in Club > Sponsors.",
            )
            .button("Open Companies", Action::Open { screen: "companies".into() })
            .button("Open Club", Action::Open { screen: "club".into() }),
        );
    }
    if has(t, &[" jaded", " jadedness", " burnout", " burnt out", " burned out", " needs a rest", " need a rest", " tired over the season"]) {
        return Some(
            Reply::new(
                Intent::Help,
                "Jadedness builds when a player plays a lot without a break and fades with rest. You see it as a Tiring or Jaded tag on Squad and \
                 Training > Players, and the fitness team warns you. A jaded player tires in matches, recovers slower and gets hurt more: a week on \
                 Rest (Training > Players, Load) or a few games out freshens him up.",
            )
            .button("Open Training", Action::Open { screen: "training".into() })
            .button("Open Squad", Action::Open { screen: "squad".into() }),
        );
    }
    if has(t, &[" free placement", " snap", " named spot", " lcb", " cdm", " lam", " ram", " second striker", " lcf", " rcf"])
        && has(t, &[" tactic", " board", " spot", " position", " place", " drag"])
    {
        return Some(
            Reply::new(
                Intent::Help,
                "On the tactics board a dragged player snaps to the nearest named spot (LCB, CDM, LAM, SS, LCF and the rest). Tick Free placement \
                 above the board to put him exactly where you let go. Click a player's name on the board to open his profile.",
            )
            .button("Open Tactics", Action::Open { screen: "tactics".into() }),
        );
    }
    let kit = has(t, &[" kit", " kits", " shirt", " shorts", " socks", " jersey"]);
    if kit
        && has(t, &[" colour", " color", " design", " pattern", " stripes", " hoops", " change"])
        && !has(t, &[" picture", " photo", " image", " studio", " logo"])
    {
        return Some(
            Reply::new(
                Intent::Open,
                "Club info > Kit editor shows the home, away, third and goalkeeper kits on a player in 3D. You pick colours, pattern, collar, sleeves, shorts, socks, \
                 the number style and where the crest and sponsor go, and it warns when two kits are too alike. \
                 The crest and logos are made in the Image Studio (Club identity on the same page).",
            )
            .button("Open Club info", Action::Open { screen: "info".into() }),
        );
    }
    if has(t, &[" logo", " crest", " badge"]) && (kit || has(t, &[" sponsor", " on the shirt", " on the kit", " reference", " brand"])) {
        return Some(
            Reply::new(
                Intent::Help,
                "Make the brand first, then the kits: in Club info > Club identity, follow the steps (crest, kit supplier logo, shirt sponsor logo, \
                 sleeve sponsor logo). The game then draws each kit as you designed it with those exact logos in place, and an AI that can edit \
                 pictures turns it into a photo; without one, the drawing is the picture.",
            )
            .button("Open Club info", Action::Open { screen: "info".into() })
            .button("Open Companies", Action::Open { screen: "companies".into() }),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(s: &str) -> Option<Reply> {
        help(&format!(" {} ", s.to_lowercase()))
    }

    #[test]
    fn answers_the_new_questions() {
        let r = ask("only show realistic transfer targets").unwrap();
        assert!(r.run.iter().any(|a| matches!(a, Action::Open { screen } if screen == "find:realistic")));
        assert!(ask("where can I see all the sponsor companies").is_some());
        assert!(ask("is my striker jaded").is_some());
        assert!(ask("how do I change the kit colours").is_some());
        assert!(ask("why isn't the crest logo on my kit picture").is_some());
        assert!(ask("what's the weather").is_none());
    }
}
