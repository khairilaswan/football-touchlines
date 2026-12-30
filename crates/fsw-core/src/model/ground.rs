//! A venue is shared by every club that plays there. Freeze a copy of the
//! four sides at kick-off so later construction cannot alter old replays.
use super::{Id, Stadium, Stand};
use crate::date::Date;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GroundStyle {
    #[default]
    Automatic,
    Heritage,
    Contemporary,
    Arena,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EstateLayout {
    #[default]
    Automatic,
    Compact,
    Training,
    Academy,
    Campus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Side {
    pub name: String,
    pub capacity: u32,
    pub tiers: u8,
    pub cover: u8,
    pub colour: String,
    pub hospitality: bool,
}

/// Clockwise from the touchline with the dugouts. Each side owns the corner
/// immediately following it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bowl {
    pub sides: [Side; 4],
    pub style: GroundStyle,
    pub corners: [bool; 4],
    pub screens: u8,
    pub towers: bool,
    pub tunnel: bool,
    pub dugouts: bool,
    pub digital: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StandWorks {
    pub club: Id,
    pub design: Bowl,
    pub closed: [bool; 4],
    pub started: Date,
    pub done: Date,
    pub cost: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BowlView {
    pub design: Bowl,
    pub closed: [bool; 4],
    /// The club has rebuilt its stands, so an authored 3D model of the old ground no longer fits.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rebuilt: bool,
}

impl Bowl {
    pub fn total(&self) -> u32 {
        self.sides.iter().fold(0u32, |a, s| a.saturating_add(s.capacity))
    }
    /// Whether the building itself differs, and not just names, seat colours or fittings. `reshapes` in stadium.ts is its twin.
    pub fn reshapes(&self, before: &Bowl) -> bool {
        let shape = |b: &Bowl| (b.style, b.corners, b.sides.each_ref().map(|s| (s.capacity, s.tiers, s.cover, s.hospitality)));
        shape(self) != shape(before)
    }
    pub fn validate(&self, limit: u32) -> Result<(), String> {
        if self.style == GroundStyle::Automatic || self.screens > 2 || !(500..=limit).contains(&self.total()) {
            return Err(format!("Choose a style and keep capacity between 500 and {limit}."));
        }
        for s in &self.sides {
            let colour = s.colour.as_bytes();
            if s.name.trim().is_empty()
                || s.name.chars().count() > 36
                || s.name.chars().any(char::is_control)
                || !(1..=3).contains(&s.tiers)
                || s.cover > 100
                || s.capacity < 50
                || s.capacity > 20000 * u32::from(s.tiers)
                || colour.len() != 7
                || colour[0] != b'#'
                || !colour[1..].iter().all(u8::is_ascii_hexdigit)
            {
                return Err("Check stand names, colours, roof coverage and seats (50 minimum, 20,000 per tier).".into());
            }
        }
        Ok(())
    }
}

impl Stadium {
    pub fn available(&self) -> u32 {
        let v = &self.record.venue;
        let open = if v.used_capacity == 0 { self.capacity } else { v.used_capacity.min(self.capacity) };
        let Some(work) = &v.stand_works else { return open };
        let lost = self.bowl().sides.iter().zip(work.closed).filter(|(_, closed)| *closed).map(|(s, _)| s.capacity / 2).sum::<u32>();
        open.min(self.capacity.saturating_sub(lost))
    }
    pub fn bowl_view(&self) -> BowlView {
        let v = &self.record.venue;
        BowlView { design: self.bowl(), closed: v.stand_works.as_ref().map_or([false; 4], |w| w.closed), rebuilt: v.rebuilt }
    }
    pub fn limit(&self) -> u32 {
        if self.record.expansion_capacity == 0 {
            150000
        } else {
            self.record.expansion_capacity.max(self.capacity).min(150000)
        }
    }
    pub fn bowl(&self) -> Bowl {
        let v = &self.record.venue;
        if let Some(b) = &v.bowl {
            return (**b).clone();
        }
        let style = match v.ground_style {
            GroundStyle::Automatic if self.opened < 1970 && self.capacity < 35000 => GroundStyle::Heritage,
            GroundStyle::Automatic if self.capacity > 40000 => GroundStyle::Arena,
            GroundStyle::Automatic => GroundStyle::Contemporary,
            style => style,
        };
        let existing = v.stands.len() == 4
            && v.stands.iter().map(|s| u64::from(s.capacity)).sum::<u64>() == u64::from(self.capacity)
            && v.stands.iter().all(|s| (50..=60000).contains(&s.capacity));
        let a = self.capacity * 3 / 10;
        let b = self.capacity / 5;
        let sides = std::array::from_fn(|i| {
            // Generated packs store N/S/E/W. The renderer orders sides S/E/N/W.
            let k = if v.stands.len() == 4 && v.stands[0].name == "North Stand" && v.stands[1].name == "South Stand" { [1, 2, 0, 3][i] } else { i };
            let prev = v.stands.get(k);
            let capacity = if existing { v.stands[k].capacity } else { [a, b, a, self.capacity - 2 * a - b][i] };
            let name = prev
                .filter(|s| !s.name.trim().is_empty())
                .map(|s| s.name.chars().take(36).collect())
                .unwrap_or_else(|| ["South Stand", "East End", "North Stand", "West End"][i].into());
            let colour = v
                .seat_colours
                .get(i)
                .or(v.seat_colours.first())
                .filter(|s| s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit))
                .cloned()
                .unwrap_or_else(|| ["#284a70", "#903c38", "#245955", "#3e517d"][(self.id as usize ^ v.look_seed as usize) % 4].into());
            Side {
                name,
                capacity,
                tiers: if capacity > 20000 {
                    3
                } else if capacity > 5000 {
                    2
                } else {
                    1
                },
                cover: prev.map_or(self.covered_pct.min(100), |s| if s.roofed { 100 } else { 0 }),
                colour,
                hospitality: i == 0 && self.capacity >= 14000,
            }
        });
        Bowl {
            sides,
            style,
            corners: [style != GroundStyle::Heritage && self.capacity >= 12000; 4],
            screens: if self.capacity > 26000 { 2 } else { 1 },
            towers: style != GroundStyle::Arena,
            tunnel: true,
            dugouts: true,
            digital: v.digital_boards,
        }
    }
    /// Finished building works. `install` alone also serves the World editor, which describes a ground and does not build one.
    pub fn rebuild(&mut self, b: Bowl) {
        self.record.venue.rebuilt |= b.reshapes(&self.bowl());
        self.install(b)
    }
    pub fn install(&mut self, b: Bowl) {
        self.capacity = b.total();
        self.covered_pct = (b.sides.iter().map(|s| s.capacity * u32::from(s.cover)).sum::<u32>() / self.capacity.max(1)) as u8;
        self.record.seats = self.capacity;
        let v = &mut self.record.venue;
        v.stands = b.sides.iter().map(|s| Stand { name: s.name.clone(), capacity: s.capacity, seats: s.capacity, roofed: s.cover > 0 }).collect();
        v.seat_colours = b.sides.iter().map(|s| s.colour.clone()).collect();
        v.digital_boards = b.digital;
        v.ground_style = b.style;
        v.bowl = Some(Box::new(b));
    }
    /// Existing card/AI capacity projects retain the chosen finishes and
    /// preferentially add seats to the smallest side.
    pub fn resize_bowl(&mut self, capacity: u32) {
        let mut b = self.bowl();
        let mut delta = i64::from(capacity.min(self.limit())) - i64::from(self.capacity);
        if delta == 0 {
            return;
        }
        let mut order = [0, 1, 2, 3];
        order.sort_by_key(|&i| b.sides[i].capacity);
        if delta < 0 {
            order.reverse()
        }
        for i in order {
            let s = &mut b.sides[i];
            let before = i64::from(s.capacity);
            s.capacity = (before + delta).clamp(50, 60000) as u32;
            s.tiers = s.tiers.max(s.capacity.div_ceil(20000) as u8);
            delta -= i64::from(s.capacity) - before;
            if delta == 0 {
                break;
            }
        }
        self.rebuild(b)
    }
}
