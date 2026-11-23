//! Names, nationalities, birth dates and looks.

use super::{clamp_u8, Gen};
use crate::date::Date;
use crate::model::{Appearance, Build, Person};
use crate::rng::Rng;

/// How people are drawn: foreign-born share and age.
pub(crate) struct PersonSpec {
    /// Multiplier on non-domestic nation weights (1.0 = pack default).
    pub foreign_mult: f64,
    pub age: u32,
}

pub(crate) struct Drawn {
    pub person: Person,
    pub culture: String,
}

impl Gen<'_> {
    pub fn draw_person(&self, rng: &mut Rng, spec: &PersonSpec) -> Drawn {
        let nations = &self.pack.names.nations;
        let weights: Vec<f64> = nations.iter().map(|n| if n.domestic { n.weight } else { n.weight * spec.foreign_mult }).collect();
        let nation = &nations[rng.weighted_index(&weights)];
        let heritage: Vec<(&String, &f64)> = nation.heritage.iter().collect();
        let hw: Vec<f64> = heritage.iter().map(|(_, w)| **w).collect();
        let culture_key = heritage[rng.weighted_index(&hw)].0.clone();
        // Redraw names that belong to a well-known real footballer.
        let (mut first, mut last) = self.draw_name(rng, &culture_key);
        for _ in 0..20 {
            if self.filter.person_allowed(&first, &last) {
                break;
            }
            (first, last) = self.draw_name(rng, &culture_key);
        }
        assert!(self.filter.person_allowed(&first, &last), "name pools for {culture_key} only produce blocked names");
        Drawn {
            person: Person {
                first_name: first,
                last_name: last,
                birth_date: self.birth_date(rng, spec.age),
                nationality: nation.code.clone(),
                aliases: Vec::new(),
                identity: crate::model::Identity { heritage: vec![culture_key.clone()], ..Default::default() },
            },
            culture: culture_key,
        }
    }

    fn draw_name(&self, rng: &mut Rng, culture_key: &str) -> (String, String) {
        let cultures = &self.pack.names.cultures;
        let culture = &cultures[culture_key];
        let own_first = !culture.first.is_empty()
            && match (&culture.first_from, culture.first_mix) {
                (None, _) => true,
                (Some(_), Some(mix)) => rng.chance(mix),
                (Some(_), None) => false,
            };
        let first = if own_first {
            rng.pick(&culture.first).clone()
        } else {
            let from = culture.first_from.as_deref().unwrap_or(culture_key);
            rng.pick(&cultures[from].first).clone()
        };
        (first, rng.pick(&culture.last).clone())
    }

    /// A birth date that makes the person exactly `age` on the start date.
    pub fn birth_date(&self, rng: &mut Rng, age: u32) -> Date {
        let month = rng.range_u32(1, 12) as u8;
        let day = rng.range_u32(1, 28) as u8;
        let s = self.start;
        let year = if (month, day) <= (s.month, s.day) { s.year - age as i32 } else { s.year - age as i32 - 1 };
        Date::new(year, month, day)
    }

    pub fn appearance(&self, rng: &mut Rng, culture_key: &str, age: u32, height_mean: f64) -> Appearance {
        let culture = &self.pack.names.cultures[culture_key];
        let skin_tone = rng.weighted_index(&culture.skin) as u8 + 1;
        let hair_names: Vec<&String> = culture.hair.keys().collect();
        let hair_weights: Vec<f64> = culture.hair.values().copied().collect();
        let mut hair_colour = hair_names[rng.weighted_index(&hair_weights)].clone();
        let mut hair_style = rng.pick(&self.pack.names.hair_styles).clone();
        if age >= self.pack.names.hair_styles_bald_age && rng.chance(0.3) {
            hair_style = "Receding".into();
        }
        if age >= 45 && rng.chance(0.5) {
            hair_colour = "Grey".into();
        }
        let builds = [Build::Slim, Build::Lean, Build::Athletic, Build::Stocky, Build::Powerful];
        let build = builds[rng.weighted_index(&[1.0, 3.0, 4.0, 1.5, 1.5])];
        let height = rng.normal(height_mean, 6.0).clamp(158.0, 204.0);
        let build_offset = match build {
            Build::Slim => -9.0,
            Build::Lean => -5.0,
            Build::Athletic => -1.0,
            Build::Stocky => 4.0,
            Build::Powerful => 7.0,
        };
        let weight = height - 104.0 + build_offset + rng.normal(0.0, 3.0);
        Appearance {
            height_cm: clamp_u8(height, 150, 210),
            weight_kg: clamp_u8(weight, 52, 110),
            build,
            skin_tone,
            hair_style,
            hair_colour,
            face_seed: rng.next_u64(),
            dna: Default::default(),
        }
    }
}
