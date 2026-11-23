//! What the assistant knows about where the day starts, academy staff
//! knowledge, the formations' named spots and stadium naming rights
//! (Nov 2026, second build).

use super::{has, Action, Intent, Reply};

/// Words for the AI assistant's system prompt.
pub(super) const HOW_TOS: &str = "MORE HOW-TOS: \
Schedule > Today: Start my day at chooses where you are at eight each morning (office, training ground, academy or home); \
the usual place is the training ground for a manager and the office for an owner or director. It takes effect from the next morning, \
and a night away in another town still starts the day at the hotel. \
Youth coaches, the head of youth development and the director of football know the academy: facility levels, building work, \
the best prospects with their potential stars, the next intake day and how the last intake went, and they hear academy news \
(previews, intakes, promotions, releases) like the rest of the club. \
The built-in formations start with every player on a named spot of the tactics board (LCB, CDM, LCF...). \
Only some other clubs sell their stadium's name to a sponsor: fewer in the lower leagues, and old grounds hardly ever.";

/// Rule replies for these features. `t` is the lower-cased text with a
/// space at each end.
pub(super) fn help(t: &str) -> Option<Reply> {
    let start =
        has(t, &[" start my day", " start the day", " day start", " wake up", " each morning", " every morning", " at eight", " at 8", " 8am", " start at"]);
    if start && has(t, &[" where", " change", " set", " choose", " office", " training ground", " academy", " home", " instead"]) {
        return Some(
            Reply::new(
                Intent::Open,
                "Schedule > Today has Start my day at: pick the office, training ground, academy or home. Managers usually start at the training \
                 ground and owners and directors at the office. It applies from tomorrow morning.",
            )
            .button("Open Schedule", Action::Open { screen: "schedule".into() }),
        );
    }
    None
}
